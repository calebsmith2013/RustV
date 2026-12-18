// SPDX-License-Identifier: GPL-3.0-only
//! Explicit sibling projects for Cargo-backed RustV workspaces.
use super::{convert, private_dir, read, Conversion};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

const MARKER: &str = ".rustv-generated";
const FORMAT: &[u8] = b"RustV project workspace 1\n";

pub(super) struct Stage {
    pub root: PathBuf,
    _guard: File,
}

fn local_name(name: &str) -> Result<&str, String> {
    if name.is_empty()
        || name.starts_with('.')
        || name.ends_with([' ', '.'])
        || name.chars().any(|c| c.is_control() || "/\\:".contains(c))
        || !matches!(
            Path::new(name).components().next(),
            Some(Component::Normal(_))
        )
    {
        return Err(format!(
            "expected a single project directory name, got {name:?}"
        ));
    }
    Ok(name)
}

fn projects(project: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let basename = project
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid workspace root")?;
    let name = PathBuf::from(local_name(basename)?);
    let mut mapping = vec![(project.to_owned(), name.clone())];
    let cfg = project.join("RustV.toml");
    if !cfg.try_exists().map_err(|e| e.to_string())? {
        return Ok(mapping);
    }
    if !cfg.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("RustV.toml must be a regular file".into());
    }
    let config = read(&cfg)?
        .parse::<toml::Table>()
        .map_err(|e| format!("{}: {e}", cfg.display()))?;
    let table = config
        .get("workspace")
        .and_then(toml::Value::as_table)
        .ok_or("RustV.toml needs a [workspace] table")?;
    if config.len() != 1
        || table
            .keys()
            .any(|k| !matches!(k.as_str(), "siblings" | "mounts"))
    {
        return Err("RustV.toml accepts [workspace] siblings and mounts only".into());
    }
    let mut destinations = BTreeSet::from([name.clone()]);
    let mut add = |value: &toml::Value, mount: Option<&str>| -> Result<(), String> {
        let component = local_name(
            value
                .as_str()
                .ok_or("expected a project name in RustV.toml")?,
        )?;
        let source = project.with_file_name(component);
        if !source.symlink_metadata().is_ok_and(|m| m.is_dir())
            || !source
                .join("Cargo.toml")
                .symlink_metadata()
                .is_ok_and(|m| m.is_file())
            || source == project
        {
            return Err(format!(
                "expected a sibling Cargo project at {}",
                source.display()
            ));
        }
        let target = match mount {
            Some(slot) => name.join(local_name(slot)?),
            None => PathBuf::from(component),
        };
        if !destinations.insert(target.clone()) {
            return Err(format!("duplicate workspace target {}", target.display()));
        }
        mapping.push((source, target));
        Ok(())
    };
    if let Some(siblings) = table.get("siblings") {
        for value in siblings
            .as_array()
            .ok_or("workspace.siblings must be an array")?
        {
            add(value, None)?;
        }
    }
    if let Some(mounts) = table.get("mounts") {
        for (slot, value) in mounts
            .as_table()
            .ok_or("workspace.mounts must be a table")?
        {
            add(value, Some(slot))?;
        }
    }
    Ok(mapping)
}

// A native engine can live outside the RustV workspace. Its dependency
// entry is relative to the original Cargo.toml, even after lowering into a
// deeper directory. No external directory needs to be read during staging.
fn dependency_path(
    path: &Path,
    source: &Path,
    relative: &Path,
    layout: &[(PathBuf, PathBuf)],
) -> Option<PathBuf> {
    if path.is_absolute() {
        return None;
    }
    let mut resolved = source.to_owned();
    for part in path.components() {
        match part {
            Component::Normal(piece) => resolved.push(piece),
            Component::CurDir => {}
            Component::ParentDir => {
                if !resolved.pop() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if resolved.starts_with(source) {
        // This covers source-local dependency paths and mount points.
        return None;
    }
    for (input, output) in layout {
        if let Ok(suffix) = resolved.strip_prefix(input) {
            let mut staged = PathBuf::new();
            for _ in relative.components() {
                staged.push("..");
            }
            staged.push(output);
            if !suffix.as_os_str().is_empty() {
                staged.push(suffix);
            }
            return (staged != path).then_some(staged);
        }
    }
    Some(source.join(path))
}

fn rebase_dependencies(
    data: &mut toml::Table,
    source: &Path,
    relative: &Path,
    layout: &[(PathBuf, PathBuf)],
) -> Result<bool, String> {
    let mut changed = false;
    let mut groups = Vec::new();
    for (key, entry) in data.iter_mut() {
        let Some(table) = entry.as_table_mut() else {
            continue;
        };
        match key.as_str() {
            "dependencies" | "dev-dependencies" | "build-dependencies" | "replace" => {
                groups.push(table);
            }
            "patch" => groups.extend(table.iter_mut().filter_map(|(_, v)| v.as_table_mut())),
            "target" | "workspace" => {
                if key == "workspace" {
                    changed |= rebase_dependencies(table, source, relative, layout)?;
                } else {
                    for target in table.iter_mut().filter_map(|(_, v)| v.as_table_mut()) {
                        changed |= rebase_dependencies(target, source, relative, layout)?;
                    }
                }
            }
            _ => {}
        }
    }
    for group in groups {
        for (_, spec) in group.iter_mut() {
            let Some(toml::Value::String(value)) = spec.get_mut("path") else {
                continue;
            };
            if let Some(rebased) = dependency_path(Path::new(value), source, relative, layout) {
                *value = rebased
                    .into_os_string()
                    .into_string()
                    .map_err(|_| format!("non-UTF-8 Cargo dependency from {}", source.display()))?;
                changed = true;
            }
        }
    }
    Ok(changed)
}

fn regular(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

// Only link files from a previous generated snapshot. The project and its
// assets never share writable inodes with the generated Cargo workspace.
pub(super) fn same_source(old: &Path, bytes: &[u8], out: &Path) -> bool {
    regular(old) && fs::read(old).is_ok_and(|s| s == bytes) && fs::hard_link(old, out).is_ok()
}

pub(super) fn same_file(old: &Path, input: &Path, out: &Path) -> bool {
    fn equal(old: &Path, input: &Path) -> std::io::Result<bool> {
        let a = old.symlink_metadata()?;
        let b = input.symlink_metadata()?;
        if !a.is_file() || !b.is_file() || a.len() != b.len() || a.permissions() != b.permissions()
        {
            return Ok(false);
        }
        let mut left = File::open(old)?;
        let mut right = File::open(input)?;
        let mut x = [0; 32768];
        let mut y = [0; 32768];
        loop {
            let n = left.read(&mut x)?;
            if n == 0 {
                return Ok(right.read(&mut y[..1])? == 0);
            }
            right.read_exact(&mut y[..n])?;
            if x[..n] != y[..n] {
                return Ok(false);
            }
        }
    }
    equal(old, input).unwrap_or(false) && fs::hard_link(old, out).is_ok()
}

fn validate_previous(root: &Path) -> Result<(), String> {
    if !root.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !regular(&root.join(MARKER))
        || !fs::read(root.join(MARKER)).is_ok_and(|b| b == FORMAT)
    {
        return Err(format!("refusing unmanaged workspace {}", root.display()));
    }
    // Reject symlinked parents in a previous tree before using hard links.
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                pending.push(entry.path());
            } else if !kind.is_file() {
                return Err(format!(
                    "non-regular generated file {}",
                    entry.path().display()
                ));
            }
        }
    }
    Ok(())
}

impl Stage {
    pub fn prepare(project: &Path) -> Result<Self, String> {
        let layout = projects(project)?;
        let main = &layout[0].1;
        let scratch = project.join(".rustv");
        if !scratch.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            private_dir(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
        }
        let lock = scratch.join("workspace.lock");
        if lock.symlink_metadata().is_ok_and(|m| !m.is_file()) {
            return Err(format!(
                "expected a regular lock file at {}",
                lock.display()
            ));
        }
        let guard = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock)
            .map_err(|e| format!("{}: {e}", lock.display()))?;
        guard
            .try_lock()
            .map_err(|e| format!("workspace is busy: {e}"))?;
        let live = scratch.join("generated");
        let old = scratch.join("previous");
        let fresh = scratch.join(format!("stage-{}", std::process::id()));
        if old.symlink_metadata().is_ok() {
            validate_previous(&old)?;
            if live.symlink_metadata().is_ok() {
                validate_previous(&live)?;
                fs::remove_dir_all(&old).map_err(|e| e.to_string())?;
            } else {
                fs::rename(&old, &live).map_err(|e| e.to_string())?;
            }
        }
        let exists = live.symlink_metadata().is_ok();
        if exists {
            validate_previous(&live)?;
        }
        private_dir(&fresh).map_err(|e| format!("{}: {e}", fresh.display()))?;
        let result = (|| -> Result<(), String> {
            fs::write(fresh.join(MARKER), FORMAT).map_err(|e| e.to_string())?;
            let index = super::cache::Index::open(&live);
            for (source, relative) in &layout {
                let last = live.join(relative);
                let output = fresh.join(relative);
                convert(
                    source,
                    Some(&output),
                    Conversion::Stage(exists.then_some(last.as_path()), index.as_ref()),
                    false,
                )?;
                // Stop Cargo before it tries to parse the .rv-only ancestor
                // package as a Rust workspace. Never modify the input manifest.
                if relative.components().count() == 1 {
                    let manifest = output.join("Cargo.toml");
                    let data = read(&manifest)?;
                    let mut table = data
                        .parse::<toml::Table>()
                        .map_err(|e| format!("Cargo.toml: {e}"))?;
                    let rebased = rebase_dependencies(&mut table, source, relative, &layout)?;
                    if rebased || !table.contains_key("workspace") {
                        let mut adjusted = if rebased {
                            toml::to_string(&table).map_err(|e| e.to_string())?
                        } else {
                            data
                        };
                        if !table.contains_key("workspace") {
                            adjusted.push_str("\n[workspace]\n");
                        }
                        fs::remove_file(&manifest).map_err(|e| e.to_string())?;
                        if !same_source(&last.join("Cargo.toml"), adjusted.as_bytes(), &manifest) {
                            File::create_new(&manifest)
                                .and_then(|mut f| f.write_all(adjusted.as_bytes()))
                                .map_err(|e| e.to_string())?;
                        }
                    }
                    // Cargo may have resolved an initially unlocked project.
                    // Keep its selections across edits to .rv files. A lock
                    // supplied by the project itself always takes precedence.
                    let lock = output.join("Cargo.lock");
                    let previous_lock = last.join("Cargo.lock");
                    if !lock.try_exists().map_err(|e| e.to_string())?
                        && regular(&previous_lock)
                        && fs::read(last.join("Cargo.toml")).is_ok_and(|bytes| {
                            fs::read(&manifest).is_ok_and(|current| bytes == current)
                        })
                    {
                        fs::copy(previous_lock, lock).map_err(|e| e.to_string())?;
                    }
                }
            }
            let reused = match index {
                Some(index) => index.save(&fresh).map_err(|e| e.to_string())?,
                None => 0,
            };
            if exists {
                fs::rename(&live, &old).map_err(|e| e.to_string())?;
            }
            if let Err(e) = fs::rename(&fresh, &live) {
                if exists {
                    fs::rename(&old, &live).map_err(|restore| format!("{e}: {restore}"))?;
                }
                return Err(e.to_string());
            }
            if exists {
                fs::remove_dir_all(&old).map_err(|e| e.to_string())?;
            }
            if reused > 0 {
                eprintln!("reused {reused} native translations");
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&fresh);
        }
        result?;
        Ok(Self {
            root: live.join(main),
            _guard: guard,
        })
    }
}
