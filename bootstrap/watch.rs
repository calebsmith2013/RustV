// SPDX-License-Identifier: GPL-3.0-only
//! Portable project watching. Re-resolve the graph only when a source,
//! manifest, embedded file or set of sibling filenames changes.
use super::{assets, driver_path, launch::option, tokens, workspace, Result};
use std::collections::{hash_map::DefaultHasher, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub(super) const USAGE: &str = "rustv watch [check | build | test | run] [PROJECT] [--lib] [--fast] [--locked] [--filter TEXT] [--incremental-dir DIR] [--interval MS] [--once]";

// Sources and dependency locks must work on filesystems with coarse clocks
// and when an editor preserves timestamps. Stream a bounded snapshot so a
// concurrently growing file cannot keep a polling pass alive indefinitely.
fn contents(path: &Path, mut remaining: u64) -> std::io::Result<u64> {
    let mut file = fs::File::open(path)?;
    let mut hash = DefaultHasher::new();
    let mut buffer = [0; 16384];
    while remaining != 0 {
        let count = remaining.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..count])?;
        hash.write(&buffer[..count]);
        remaining -= count as u64;
    }
    Ok(hash.finish())
}

fn file_fingerprint(path: &Path, state: &mut DefaultHasher) {
    path.hash(state);
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    meta.file_type().hash(state);
    let meta = if meta.is_symlink() {
        fs::read_link(path).ok().hash(state);
        let Ok(target) = fs::metadata(path) else {
            return;
        };
        target
    } else {
        meta
    };
    meta.len().hash(state);
    // Keep large media files cheap to watch. All RustV sources, manifests
    // and lock files use their contents, regardless of size.
    let source = path.extension().is_some_and(|ext| ext == "rv")
        || path
            .file_name()
            .is_some_and(|name| name == "RustV.toml" || name == super::lockfile::NAME);
    if meta.is_file() && (source || meta.len() <= 131072) {
        if let Ok(hash) = contents(path, meta.len()) {
            Some(hash).hash(state);
            return;
        }
    }
    None::<u64>.hash(state);
    meta.modified().ok().hash(state);
}

pub(super) struct Watch {
    files: BTreeSet<PathBuf>,
    folders: BTreeSet<PathBuf>,
    tests: bool,
    previous: u64,
}

impl Watch {
    pub(super) fn new(args: &[OsString], tests: bool, extra: &[PathBuf]) -> Result<Self> {
        let mut watch = Self {
            files: extra.iter().cloned().collect(),
            folders: BTreeSet::new(),
            tests,
            previous: 0,
        };
        let mut root = PathBuf::from(".");
        let files = if let Some(project) = workspace::resolve(args)? {
            root = project.root.clone();
            watch.files.extend(project.manifests.iter().cloned());
            watch.files.insert(project.root.join("RustV.toml"));
            watch.files.insert(project.root.join(super::lockfile::NAME));
            let mut files = project.files.clone();
            if tests {
                files.extend(project.tests()?);
                watch.folders.insert(project.root.join("tests"));
            }
            for source in &files {
                if let Some(parent) = source.parent() {
                    watch.folders.insert(parent.to_owned());
                    watch.files.insert(parent.join("RustV.toml"));
                }
            }
            files
        } else {
            args.iter().map(PathBuf::from).collect()
        };
        for path in files {
            if let Ok(text) = fs::read_to_string(&path) {
                // Missing assets are also inputs. Creating one after a failed
                // compile must immediately repair a running preview.
                if text.contains("embed_") || tests && text.contains("fixture") {
                    if let Ok(words) = tokens(&text, &mut vec![]) {
                        for call in words.windows(3) {
                            if let Some(relative) = assets::embedded_path(call) {
                                watch.files.insert(path.with_file_name(relative));
                            } else if tests
                                && matches!(call[0].as_str(), "fixture" | "fixture_bytes")
                                && call[1] == "("
                            {
                                if let Ok(relative) = assets::relative(&call[2]) {
                                    watch
                                        .files
                                        .insert(root.join("tests/fixtures").join(relative));
                                }
                            }
                        }
                    }
                }
            }
            watch.files.insert(path);
        }
        watch.previous = watch.fingerprint();
        Ok(watch)
    }

    fn fingerprint(&self) -> u64 {
        let mut state = DefaultHasher::new();
        for path in &self.files {
            file_fingerprint(path, &mut state);
        }
        for path in &self.folders {
            if let Ok(files) = workspace::siblings(path) {
                for file in files {
                    if self.tests || !workspace::test_file(&file) {
                        file.hash(&mut state);
                    }
                }
            }
        }
        state.finish()
    }

    pub(super) fn changed(&mut self) -> bool {
        let next = self.fingerprint();
        let changed = next != self.previous;
        self.previous = next;
        changed
    }
}

pub(super) fn interval(args: &mut Vec<OsString>) -> Result<Duration> {
    let ms = if let Some(value) = option(args, "--interval")? {
        value
            .to_str()
            .and_then(|s| s.parse().ok())
            .filter(|n| (50..=60_000).contains(n))
            .ok_or("choose a polling interval from 50 to 60000 milliseconds")?
    } else {
        300
    };
    Ok(Duration::from_millis(ms))
}

pub(super) fn take(args: &mut Vec<OsString>, name: &str) -> bool {
    if let Some(index) = args.iter().position(|arg| arg == name) {
        args.remove(index);
        true
    } else {
        false
    }
}

pub(super) fn run(mut args: Vec<OsString>) -> Result<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: {USAGE}\n  --lib selects a library check. --filter selects tests by name.\n  --fast rechecks changed RustV bodies without a native backend.\n  --locked verifies RustV.lock on each pass.\n  --incremental-dir reuses compiler data in the given directory.");
        return Ok(());
    }
    let interval = interval(&mut args)?;
    let once = take(&mut args, "--once");
    let library = take(&mut args, "--lib");
    let fast = take(&mut args, "--fast");
    let locked = take(&mut args, "--locked");
    let filter = option(&mut args, "--filter")?;
    let incremental = option(&mut args, "--incremental-dir")?;
    let action = if args
        .first()
        .is_some_and(|arg| matches!(arg.to_str(), Some("check" | "build" | "run" | "test")))
    {
        args.remove(0)
    } else {
        OsString::from("check")
    };
    let tests = action == "test";
    if fast && (action != "check" || incremental.is_some())
        || library && action != "check"
        || filter.is_some() && !tests
        || incremental.as_ref().is_some_and(|path| path.is_empty())
        || args
            .iter()
            .any(|arg| arg.as_encoded_bytes().starts_with(b"-"))
    {
        return Err(format!("usage: {USAGE}"));
    }
    // Keep observing the graph when a dependency edit invalidates the lock.
    // The child checks the lock again on every pass, including after repair.
    let mut watch = Watch::new(&args, tests, &[])?;
    let mut cmd = Command::new(driver_path()?);
    cmd.arg(&action);
    if library {
        cmd.arg("--lib");
    }
    if locked {
        cmd.arg("--locked");
    }
    if let Some(filter) = filter {
        cmd.arg("--filter").arg(filter);
    }
    if let Some(directory) = incremental {
        if action == "check" {
            cmd.arg("--incremental-dir").arg(directory);
        } else {
            cmd.env("RUSTV_INCREMENTAL_DIR", directory);
        }
    }
    cmd.args(&args);
    let mut session = super::frontend::Session::default();
    loop {
        println!("Running rustv {}", action.to_string_lossy());
        let success = if fast {
            let mut sources = args.clone();
            if locked {
                sources.push("--locked".into());
            }
            match workspace::expand(&mut sources, None)
                .and_then(|_| session.check(&sources, library, None, None))
            {
                Ok(()) => true,
                Err(message) => {
                    eprintln!("rustv: {message}");
                    false
                }
            }
        } else {
            cmd.status()
                .map_err(|e| format!("cannot run the compiler: {e}"))?
                .success()
        };
        if once {
            return if success {
                Ok(())
            } else {
                Err(format!("{} failed", action.to_string_lossy()))
            };
        }
        println!(
            "{} · watching for changes (Ctrl+C to stop)",
            if success { "Passed" } else { "Failed" }
        );
        loop {
            std::thread::sleep(interval);
            if watch.changed() {
                break;
            }
        }
        if let Ok(next) = Watch::new(&args, tests, &[]) {
            watch = next;
        }
    }
}
