// SPDX-License-Identifier: GPL-3.0-only
//! Portable project watching. Re-resolve the graph only when a source,
//! manifest, embedded file or set of sibling filenames changes.
use super::{assets, driver_path, launch::option, tokens, workspace, Result};
use std::collections::{hash_map::DefaultHasher, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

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
                            if matches!(call[0].as_str(), "embed_text" | "embed_bytes")
                                && call[1] == "("
                            {
                                if let Ok(relative) = assets::relative(&call[2]) {
                                    watch.files.insert(path.with_file_name(relative));
                                }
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
            path.hash(&mut state);
            if let Ok(meta) = fs::metadata(path) {
                meta.len().hash(&mut state);
                meta.modified().ok().hash(&mut state);
                // Small inputs can change on filesystems with coarse clocks.
                if meta.is_file() && meta.len() <= 131072 {
                    if let Ok(bytes) = fs::read(path) {
                        bytes.hash(&mut state);
                    }
                }
            }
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
    const USAGE: &str = "usage: rustv watch [check | build | test | run] [PROJECT] [--lib] [--interval MS] [--once]";
    let interval = interval(&mut args)?;
    let once = take(&mut args, "--once");
    let library = take(&mut args, "--lib");
    let action = if args
        .first()
        .is_some_and(|arg| matches!(arg.to_str(), Some("check" | "build" | "run" | "test")))
    {
        args.remove(0)
    } else {
        OsString::from("check")
    };
    if library && action != "check"
        || args
            .iter()
            .any(|arg| arg.as_encoded_bytes().starts_with(b"-"))
    {
        return Err(USAGE.into());
    }
    let tests = action == "test";
    let mut watch = Watch::new(&args, tests, &[])?;
    let mut cmd = Command::new(driver_path()?);
    cmd.arg(&action);
    if library {
        cmd.arg("--lib");
    }
    cmd.args(&args);
    loop {
        println!("Running rustv {}", action.to_string_lossy());
        let result = cmd
            .status()
            .map_err(|e| format!("cannot run the compiler: {e}"))?;
        if once {
            return if result.success() {
                Ok(())
            } else {
                Err(format!("{} failed", action.to_string_lossy()))
            };
        }
        println!(
            "{} · watching for changes (Ctrl+C to stop)",
            if result.success() { "Passed" } else { "Failed" }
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
