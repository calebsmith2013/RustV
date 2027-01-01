// SPDX-License-Identifier: GPL-3.0-only
//! Per-project identities for rustc's dependency graph. These hashes only
//! name work directories and modules. They never establish cache validity.
use std::collections::{hash_map::DefaultHasher, BTreeSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

// Lexically earlier siblings should not renumber unchanged modules.
// Relative identities also cover dependencies outside the package root.
pub(super) fn module_id(root: &Path, path: &Path, used: &mut BTreeSet<u64>) -> u64 {
    let mut hash = DefaultHasher::new();
    match path
        .canonicalize()
        .ok()
        .and_then(|file| super::lockfile::relative(root, &file).ok())
    {
        Some(relative) => relative.hash(&mut hash),
        None => path.hash(&mut hash),
    }
    let mut id = hash.finish();
    while !used.insert(id) {
        id = id.wrapping_add(1);
    }
    id
}

// The native backend reads codegen options as Unicode. Refuse a
// non-text directory before creating a cache or spawning that process.
fn directory(path: &Path) -> super::Result<&str> {
    path.to_str().ok_or_else(|| {
        format!("the native compiler needs a UTF-8 incremental directory: {}", path.display())
    })
}

pub(super) fn argument(dir: &Path) -> super::Result<String> {
    Ok(format!("incremental={}", directory(dir)?))
}

// rustc tracks source paths as well as their contents.
// Reuse the name, never the contents. A busy or stale name belongs to
// someone else, so that build can still use the normal private stage.
pub(super) struct ModuleFile(pub(super) PathBuf);

impl ModuleFile {
    pub(super) fn claim(dir: &Path, module: &str) -> super::Result<Option<Self>> {
        let absolute = std::path::absolute(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        directory(&absolute)?;
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = absolute.join("rustv-module.rs");
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let owned = Self(path);
        let result = file.write_all(module.as_bytes());
        drop(file);
        result.map_err(|e| format!("{}: {e}", owned.0.display()))?;
        Ok(Some(owned))
    }
}

impl Drop for ModuleFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

// Stdin has no persistent source identity. Changing even one literal can
// therefore invalidate otherwise reusable work across the application.
// Keep each program and target separate while sharing that stable name.
pub(super) fn application_dir(
    root: &Path,
    plan: &super::LinkPlan<'_>,
    output: &Path,
) -> super::Result<PathBuf> {
    let mut hash = DefaultHasher::new();
    let identity = plan.libraries.incremental_project.as_deref();
    #[cfg(portable_sdk)]
    let identity = plan.portable.program_manifest.as_deref().or(identity);
    let explicit;
    let path = match identity {
        Some(root) => root,
        None => {
            explicit = std::path::absolute(plan.input).map_err(|e| e.to_string())?;
            &explicit
        }
    };
    path.hash(&mut hash);
    output.file_name().hash(&mut hash);
    plan.optimize.hash(&mut hash);
    let kind = if plan.checking {
        "rustv-check"
    } else {
        "rustv-app"
    };
    Ok(root.join(kind).join(format!("{:016x}", hash.finish())))
}

pub(super) fn application(
    backend: &mut std::process::Command,
    dir: &Path,
    plan: &super::LinkPlan<'_>,
) -> super::Result<Option<ModuleFile>> {
    let option = argument(dir)?;
    // Merging a whole project into a few units invalidates most objects
    // when a new source is inserted. Leave room for separate modules
    // during development, while bounding the cost of multi-target links.
    let units = if plan.partition && !plan.optimize {
        128
    } else {
        16
    };
    backend
        .arg("-C")
        .arg(option)
        .arg(format!("-Ccodegen-units={units}"));
    let owned = ModuleFile::claim(dir, plan.code)?;
    if let Some(file) = &owned {
        let mut remap = std::ffi::OsString::from("--remap-path-prefix=");
        remap.push(&file.0);
        remap.push("=rustv/app.rs");
        backend.arg(remap);
    }
    Ok(owned)
}
