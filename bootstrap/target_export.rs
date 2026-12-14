// SPDX-License-Identifier: GPL-3.0-only
//! Export prebuilt packs for use with a matching native driver. Keep
//! rustc, LLD, the import tool and host executables in the original kit.
use super::{installed_packs, read, staging_dir, target_sysroot, Pack, Result, Stage};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(super) const USAGE: &str = "rustv1 targets --export DIR [--target TRIPLE ...]";

pub(super) fn libraries(root: &Path, target: &str) -> Result<PathBuf> {
    let lib = root.join("lib/rustlib").join(target).join("lib");
    let entries = fs::read_dir(&lib).map_err(|e| format!("{}: {e}", lib.display()))?;
    for entry in entries {
        let file = entry.map_err(|e| e.to_string())?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("libstd-") && name.ends_with(".rlib") && file.path().is_file() {
            return Ok(lib);
        }
    }
    Err(format!(
        "missing target standard library in {}",
        lib.display()
    ))
}

fn copy(source: &Path, dest: &Path) -> io::Result<()> {
    let kind = source.symlink_metadata()?.file_type();
    if kind.is_file() {
        fs::copy(source, dest)?;
    } else if kind.is_dir() {
        fs::create_dir_all(dest)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy(&entry.path(), &dest.join(entry.file_name()))?;
        }
    } else {
        return Err(io::Error::other(format!(
            "expected a regular SDK file: {}",
            source.display()
        )));
    }
    Ok(())
}

fn copy_pack(pack: &Pack, rust: &Path, out: &Path) -> Result<()> {
    let manifest = read(&pack.lib.join("sdk.version"))?;
    if !manifest.lines().any(|s| s == "prebuilt-runtime")
        || manifest.lines().any(|s| s == "host-toolchain")
    {
        return Err(format!(
            "{} needs a kit built with --prebuilt-runtime",
            pack.target
        ));
    }
    crate::platform_runtime::verify(&pack.lib, &pack.target, &manifest)?;
    let local = target_sysroot(&pack.lib, &manifest);
    let libs = libraries(local.as_deref().unwrap_or(rust), &pack.target)?;
    let dest = out.join(&pack.target);
    // A single-target installation can share its root with the driver,
    // manual, user examples and toolchain. Only copy pack inputs.
    let install = || -> io::Result<()> {
        fs::create_dir(&dest)?;
        for entry in fs::read_dir(&pack.lib)? {
            let file = entry?;
            let name = file.file_name();
            let s = name.to_string_lossy();
            if matches!(
                s.as_ref(),
                "VERSION" | "stdlib-deps" | "packages" | "runtime"
            ) || (s.starts_with("librustv_") && (s.ends_with(".rlib") || s.ends_with(".rmeta")))
            {
                copy(&file.path(), &dest.join(name))?;
            }
        }
        copy(
            &libs,
            &dest
                .join("target-std/lib/rustlib")
                .join(&pack.target)
                .join("lib"),
        )?;
        let mut metadata = String::new();
        for line in manifest.lines() {
            if line == "portable" && local.is_none() {
                metadata.push_str("target-std\n");
            }
            metadata.push_str(line);
            metadata.push('\n');
        }
        fs::write(dest.join("sdk.version"), metadata)
    };
    install().map_err(|e| format!("exporting {}: {e}", pack.target))?;
    Pack::open(dest, pack.target.clone())?;
    Ok(())
}

pub(super) fn export(kit: &Path, out: &Path, names: &[String]) -> Result<()> {
    let packs = installed_packs(kit)?;
    for name in names {
        if !packs.iter().any(|p| p.target == *name) {
            return Err(format!("target not installed: {name}"));
        }
    }
    let output = std::path::absolute(out).map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .ok_or(USAGE)?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(kit.canonicalize().map_err(|e| e.to_string())?)
        || !matches!(output.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
    {
        return Err("choose a new export directory outside the SDK".into());
    }
    let stage = Stage(staging_dir(&parent)?);
    let root = stage.0.join("packs");
    fs::create_dir(&root).map_err(|e| e.to_string())?;
    let rust = kit.join("toolchain/rust");
    for pack in &packs {
        if names.is_empty() || names.contains(&pack.target) {
            copy_pack(pack, &rust, &root)?;
        }
    }
    for name in ["LICENSE", "runtime-notices", "licenses"] {
        let source = kit.join(name);
        if source.try_exists().map_err(|e| e.to_string())? {
            copy(&source, &root.join(name)).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    let notices = rust.join("share/doc/rust");
    copy(&notices, &root.join("rust-notices"))
        .map_err(|e| format!("{}: {e}", notices.display()))?;
    fs::rename(&root, &output).map_err(|e| format!("{}: {e}", output.display()))?;
    println!("{}", output.display());
    Ok(())
}
