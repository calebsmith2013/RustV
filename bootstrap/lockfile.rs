// SPDX-License-Identifier: GPL-3.0-only
//! Reproduce the resolved local dependency graph without pinning edits to
//! the root project. File identities are relative to the root, so the whole
//! workspace can move between machines, including across drive letters.
use super::{assets, driver_path, launch::Work, tokens, workspace, Result};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(super) const NAME: &str = "RustV.lock";
const FORMAT: &str = "# RustV dependency lock v1\n";
const USAGE: &str = "usage: rustv lock [--check] [PROJECT]";

pub(super) fn relative(root: &Path, path: &Path) -> Result<String> {
    let common = root
        .ancestors()
        .find(|p| path.starts_with(p))
        .ok_or("a dependency lock requires paths on the same volume")?;
    let mut parts = vec![".."; root.strip_prefix(common).unwrap().components().count()];
    for part in path.strip_prefix(common).unwrap().components() {
        let name = part
            .as_os_str()
            .to_str()
            .ok_or("lock paths must be UTF-8")?;
        if name.contains('\\') || name.chars().any(char::is_control) {
            return Err("lock paths cannot contain backslashes or control characters".into());
        }
        parts.push(name);
    }
    Ok(parts.join("/"))
}

fn inputs(project: &workspace::Project, root: &Path) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for path in &project.manifests {
        if path != &project.root.join("RustV.toml") {
            let file = fs::canonicalize(path).map_err(|e| e.to_string())?;
            names.insert(relative(root, &file)?);
        }
    }
    for file in &project.dependencies {
        names.insert(relative(root, file)?);
        let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        if !text.contains("embed_") {
            continue;
        }
        let parent = file.parent().ok_or("missing source directory")?;
        let words = tokens(&text, &mut vec![])?;
        for name in words.windows(3).filter_map(assets::embedded_path) {
            let asset = parent.join(name);
            let target = asset
                .canonicalize()
                .map_err(|e| format!("{}: {e}", asset.display()))?;
            if !target.starts_with(parent) || !target.is_file() {
                return Err(format!("invalid dependency asset {}", asset.display()));
            }
            // Keep the literal path. A symlink retargeted to a file with
            // different contents must change its digest too.
            names.insert(relative(root, &asset)?);
        }
    }
    Ok(names)
}

fn contents(project: &workspace::Project) -> Result<String> {
    let root = project.root.canonicalize().map_err(|e| e.to_string())?;
    let mut lock = String::from(FORMAT);
    for (alias, path) in &project.bindings {
        lock.push_str(&format!("dependency {alias}  {}\n", relative(&root, path)?));
    }
    let names = inputs(project, &root)?;
    if names.is_empty() {
        return Ok(lock);
    }
    let tool =
        driver_path()?.with_file_name(format!("rustv-import{}", std::env::consts::EXE_SUFFIX));
    let mut reader = Command::new(tool)
        .arg("--hash-files")
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start the SDK file reader: {e}"))?;
    let sent: std::io::Result<()> = {
        let mut stdin = reader.stdin.take().unwrap();
        names.iter().try_for_each(|name| {
            stdin.write_all(name.as_bytes())?;
            stdin.write_all(&[0])
        })
    };
    let output = reader.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    sent.map_err(|e| e.to_string())?;
    let raw = std::str::from_utf8(&output.stdout).map_err(|_| "invalid digest output")?;
    let mut hashes = raw.lines();
    for name in names {
        let hash = hashes
            .next()
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("incomplete file digest from rustv-import")?;
        lock.push_str(&format!("sha256 {hash}  {name}\n"));
    }
    if hashes.next().is_some() {
        return Err("unexpected file digest from rustv-import".into());
    }
    Ok(lock)
}

fn previous(path: &Path) -> Result<Option<String>> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
        Ok(meta) if meta.is_file() && meta.len() <= 16 * 1024 * 1024 => {
            let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let raw = raw.replace("\r\n", "\n");
            if !raw.starts_with(FORMAT) {
                return Err(format!(
                    "unrecognized {}. Leave it in place or move it before creating a lock",
                    path.display()
                ));
            }
            Ok(Some(raw))
        }
        _ => Err(format!(
            "{} must be a regular lockfile under 16 MiB",
            path.display()
        )),
    }
}

pub(super) fn verify(project: &workspace::Project) -> Result<()> {
    let path = project.root.join(NAME);
    let saved = previous(&path)?
        .ok_or_else(|| format!("missing {}. Run rustv lock first", path.display()))?;
    let current = contents(project)?;
    if current == saved {
        return Ok(());
    }
    let old: BTreeSet<_> = saved.lines().collect();
    let new: BTreeSet<_> = current.lines().collect();
    let name = new
        .difference(&old)
        .next()
        .or_else(|| old.difference(&new).next())
        .and_then(|line| line.split_once("  "))
        .map(|(_, path)| path)
        .unwrap_or("file order");
    Err(format!(
        "{} is out of date for {name}. Review the dependency changes and run rustv lock",
        path.display()
    ))
}

// Stage every selected lock before publishing the first. Bad manifests,
// missing assets and unrecognized existing locks cannot partially update
// a workspace. Each individual rename or new-file link is atomic.
struct Prepared {
    path: PathBuf,
    count: usize,
    update: Option<(Work, Option<String>)>,
}

impl Prepared {
    fn stage(project: &workspace::Project) -> Result<Self> {
        let path = project.root.join(NAME);
        let old = previous(&path)?;
        let raw = contents(project)?;
        if raw.len() > 16 * 1024 * 1024 {
            return Err("dependency lock exceeds 16 MiB".into());
        }
        let update = if old.as_ref() == Some(&raw) {
            None
        } else {
            let work = Work::new(&project.root)?;
            fs::write(work.0.join(NAME), raw).map_err(|e| e.to_string())?;
            Some((work, old))
        };
        Ok(Self {
            path,
            count: project.bindings.len(),
            update,
        })
    }

    fn publish(self) -> Result<()> {
        let path = self.path;
        if let Some((work, old)) = self.update {
            let staged = work.0.join(NAME);
            if old.is_some() {
                if previous(&path)? != old {
                    return Err(format!("{} changed while generating it", path.display()));
                }
                fs::rename(staged, &path).map_err(|e| e.to_string())?;
            } else {
                // Publish without clobbering an unrelated file created concurrently.
                fs::hard_link(&staged, &path)
                    .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
            }
        }
        println!(
            "Locked {} local dependencies in {}",
            self.count,
            path.display()
        );
        Ok(())
    }
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let mut args = args.to_vec();
    let check = super::watch::take(&mut args, "--check");
    let projects = if workspace::Group::requested(&args) {
        if args.iter().any(|a| a == "--locked") {
            return Err("use lock --check to verify workspace dependencies".into());
        }
        workspace::Group::load(&args)?.projects
    } else {
        if args
            .iter()
            .any(|arg| arg.as_encoded_bytes().starts_with(b"-"))
        {
            return Err(USAGE.into());
        }
        vec![workspace::resolve(&args)?.ok_or(USAGE)?]
    };
    if check {
        for project in &projects {
            verify(project)?;
            println!("Verified {}", project.root.join(NAME).display());
        }
        return Ok(());
    }
    let staged = projects
        .iter()
        .map(Prepared::stage)
        .collect::<Result<Vec<_>>>()?;
    for lock in staged {
        lock.publish()?;
    }
    Ok(())
}
