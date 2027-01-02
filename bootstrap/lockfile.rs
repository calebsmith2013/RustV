// SPDX-License-Identifier: GPL-3.0-only
//! Reproduce the resolved local dependency graph without pinning edits to
//! the root project. File identities are relative to the root, so the whole
//! workspace can move between machines, including across drive letters.
use super::{launch::Work, tokens, workspace, Result};
#[cfg(not(rv_prebuilt))]
use super::assets;
#[cfg(not(rv_prebuilt))]
use super::driver_path;
#[cfg(any(not(rv_prebuilt), not(rv_scanner)))]
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
#[cfg(not(rv_prebuilt))]
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(not(rv_prebuilt))]
use std::process::{Command, Stdio};

pub(super) const NAME: &str = "RustV.lock";
#[cfg(not(rv_prebuilt))]
const FORMAT: &str = "# RustV dependency lock v1\n";
const USAGE: &str = "usage: rustv lock [--check] [PROJECT]";

pub(super) fn relative(root: &Path, path: &Path) -> Result<String> {
    let common = root
        .ancestors()
        .find(|p| path.starts_with(p))
        .ok_or("a dependency lock requires paths on the same volume")?;
    let parents = root.strip_prefix(common).unwrap().components().count();
    let components = path.strip_prefix(common).unwrap().components();
    #[cfg(rv_prebuilt)]
    {
        let parts = components.map(|part| part.as_os_str().to_str().map(str::to_owned)).collect();
        super::scanner::rv_lock_relative(parents as u64, super::scanner::RvList::new(parts))
    }
    #[cfg(not(rv_prebuilt))]
    {
        let mut parts = vec![".."; parents];
        for part in components {
            let name = part.as_os_str().to_str().ok_or("lock paths must be UTF-8")?;
            if name.contains('\\') || name.chars().any(char::is_control) {
                return Err("lock paths cannot contain backslashes or control characters".into());
            }
            parts.push(name);
        }
        Ok(parts.join("/"))
    }
}

#[cfg(rv_prebuilt)]
fn inputs(project: &workspace::Project, root: &Path) -> Result<super::scanner::RvList<String>> {
    use super::scanner::{rv_lock_inputs, RvList};
    let manifest = project.root.join("RustV.toml");
    let units: Vec<_> = project.units.iter().collect();
    let files: Vec<_> = project.dependencies.iter().collect();
    rv_lock_inputs(
        project.manifests.len() as u64,
        |i| {
            let path = &project.manifests[i as usize];
            if path == &manifest { return Ok(None); }
            let file = fs::canonicalize(path).map_err(|e| e.to_string())?;
            relative(root, &file).map(Some)
        },
        units.len() as u64,
        |i| {
            let (id, unit) = units[i as usize];
            let r = &unit.resources;
            (id == root, (r.assets.len() + r.licenses.len()) as u64)
        },
        |i, j| {
            let unit = units[i as usize].1;
            let r = &unit.resources;
            let j = j as usize;
            let name = r.assets.get(j).unwrap_or_else(|| &r.licenses[j - r.assets.len()]);
            relative(root, &unit.resource(name)?)
        },
        files.len() as u64,
        |i| {
            let path = files[i as usize];
            let name = relative(root, path)?;
            let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((name, text))
        },
        |text| tokens(&text, &mut vec![]).map(RvList::new),
        |i, name| {
            let parent = files[i as usize].parent().ok_or("missing source directory")?;
            let asset = parent.join(name);
            let target = asset.canonicalize().map_err(|e| format!("{}: {e}", asset.display()))?;
            if !target.starts_with(parent) || !target.is_file() {
                return Err(format!("invalid dependency asset {}", asset.display()));
            }
            relative(root, &asset)
        },
    )
}

#[cfg(not(rv_prebuilt))]
fn inputs(project: &workspace::Project, root: &Path) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for path in &project.manifests {
        if path != &project.root.join("RustV.toml") {
            let file = fs::canonicalize(path).map_err(|e| e.to_string())?;
            names.insert(relative(root, &file)?);
        }
    }
    for (id, unit) in &project.units {
        if id != root {
            for name in unit.resources.assets.iter().chain(&unit.resources.licenses) {
                names.insert(relative(root, &unit.resource(name)?)?);
            }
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
        for name in assets::embedded_paths(words) {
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

// Match the importer's streaming file reads. Keep names relative on the
// wire and open them against the project root without changing cwd.
#[cfg(rv_prebuilt)]
fn file_digest(root: &Path, name: String) -> Result<String> {
    let mut file = fs::File::open(root.join(&name)).map_err(|e| format!("{name}: {e}"))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err(format!("expected a regular dependency file: {name}"));
    }
    let mut digest = super::sdk_digest::Sha256::new();
    std::io::copy(&mut file, &mut digest).map_err(|e| format!("{name}: {e}"))?;
    Ok(digest.finish())
}

#[cfg(rv_prebuilt)]
pub(super) fn contents(project: &workspace::Project) -> Result<String> {
    use super::scanner::{rv_lock_contents, RvList};
    let root = project.root.canonicalize().map_err(|e| e.to_string())?;
    let mut bindings = Vec::with_capacity(project.bindings.len());
    for (alias, path) in &project.bindings {
        bindings.push((alias.clone(), relative(&root, path)?));
    }
    rv_lock_contents(RvList::new(bindings), inputs(project, &root)?, |name| file_digest(&root, name))
}

#[cfg(not(rv_prebuilt))]
pub(super) fn contents(project: &workspace::Project) -> Result<String> {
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
            #[cfg(rv_prebuilt)]
            let parsed = super::scanner::rv_lock_existing(raw);
            #[cfg(not(rv_prebuilt))]
            let parsed = {
                let normalized = raw.replace("\r\n", "\n");
                normalized.starts_with(FORMAT).then_some(normalized)
            };
            let Some(raw) = parsed else {
                return Err(format!(
                    "unrecognized {}. Leave it in place or move it before creating a lock",
                    path.display()
                ));
            };
            Ok(Some(raw))
        }
        _ => Err(format!(
            "{} must be a regular lockfile under 16 MiB",
            path.display()
        )),
    }
}

#[cfg(rv_scanner)]
pub(super) fn verify(project: &workspace::Project) -> Result<()> {
    let path = project.root.join(NAME);
    super::scanner::rv_lock_verify(
        path.display().to_string(), previous(&path)?, || contents(project),
    )
}

#[cfg(not(rv_scanner))]
pub(super) fn verify(project: &workspace::Project) -> Result<()> {
    let path = project.root.join(NAME);
    let saved = previous(&path)?
        .ok_or_else(|| format!("missing {}. Run rustv lock first", path.display()))?;
    let current = contents(project)?;
    let name = {
        if current == saved { return Ok(()); }
        let old: BTreeSet<_> = saved.lines().collect();
        let new: BTreeSet<_> = current.lines().collect();
        new.difference(&old)
            .next()
            .or_else(|| old.difference(&new).next())
            .and_then(|line| line.split_once("  "))
            .map(|(_, path)| path)
            .unwrap_or("file order")
    };
    Err(format!(
        "{} is out of date for {name}. Review the dependency changes and run rustv lock",
        path.display()
    ))
}

// Stage every selected lock before publishing the first. Bad manifests,
// missing assets and unrecognized existing locks cannot partially update
// a workspace. Each individual rename or new-file link is atomic.
pub(super) struct Prepared {
    path: PathBuf,
    count: usize,
    update: Option<(Work, Option<String>)>,
}

impl Prepared {
    pub(super) fn stage(project: &workspace::Project) -> Result<Self> {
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

    pub(super) fn publish(self) -> Result<()> {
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

#[cfg(rv_scanner)]
fn options(args: &[OsString]) -> Result<(bool, bool, Vec<OsString>)> {
    let (workspace, check, inputs) =
        super::scanner::rv_lock_options(super::launch::option_words(args))?;
    Ok((workspace, check, inputs.into_vec().into_iter().map(|i| args[i as usize].clone()).collect()))
}

#[cfg(not(rv_scanner))]
fn options(args: &[OsString]) -> Result<(bool, bool, Vec<OsString>)> {
    let mut args = args.to_vec();
    let check = super::watch::take(&mut args, "--check");
    let workspace = workspace::Group::requested(&args);
    if workspace {
        if args.iter().any(|a| a == "--locked") {
            return Err("use lock --check to verify workspace dependencies".into());
        }
    } else {
        if args
            .iter()
            .any(|arg| arg.as_encoded_bytes().starts_with(b"-"))
        {
            return Err(USAGE.into());
        }
    }
    Ok((workspace, check, args))
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let (workspace, check, args) = options(args)?;
    let projects = if workspace {
        workspace::Group::load(&args)?.projects
    } else {
        vec![workspace::resolve(&args)?.ok_or(USAGE)?]
    };
    execute(&projects, check)
}

#[cfg(rv_scanner)]
fn execute(projects: &[workspace::Project], check: bool) -> Result<()> {
    let mut staged = std::collections::VecDeque::new();
    super::scanner::rv_lock_execute(
        projects.len() as u64, check,
        |i| {
            let project = &projects[i as usize];
            verify(project)?;
            println!("Verified {}", project.root.join(NAME).display());
            Ok(())
        },
        |i, publish| {
            if publish {
                let lock: Prepared = staged.pop_front().ok_or("missing staged dependency lock")?;
                lock.publish()
            } else {
                staged.push_back(Prepared::stage(&projects[i as usize])?);
                Ok(())
            }
        },
    )
}

#[cfg(not(rv_scanner))]
fn execute(projects: &[workspace::Project], check: bool) -> Result<()> {
    if check {
        for project in projects {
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
