// SPDX-License-Identifier: GPL-3.0-only
//! Native input for the process and system views. File descriptors keep
//! later reads relative to the selected directory throughout a sample.
use super::scope::{self, rustv, Directory};
use super::{Group, Pressure};
use std::{env::consts::ARCH, fs::File};

struct Source {
    dir: File,
    group: bool,
}

fn check_filesystem(file: &File, group: bool) -> Option<()> {
    let kind = rustv_sys::filesystem_type(file).ok()?;
    rustv::rv__pressure_filesystem(group, kind).then_some(())
}

fn child(parent: &File, part: &str, flags: u64) -> Option<File> {
    rustv_sys::open_at(parent, part.as_ref(), flags.try_into().ok()?).ok()
}

impl Source {
    fn at(path: &str, group: bool) -> Option<Self> {
        let mut dir = File::open("/").ok()?;
        let reached = rustv::rv__pressure_walk(path.into(), ARCH.into(), |name, flags| {
            let Some(next) = child(&dir, &name, flags) else {
                return false;
            };
            dir = next;
            true
        });
        if !reached {
            return None;
        }
        check_filesystem(&dir, group)?;
        Some(Self { dir, group })
    }
}

impl Directory for Source {
    fn text(&self, name: &str, limit: usize) -> Option<String> {
        let flags = rustv::rv__pressure_flags(name.into(), ARCH.into(), false)?;
        let file = child(&self.dir, name, flags)?;
        check_filesystem(&file, self.group)?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        scope::metric_text::read(file, limit as u64, false)
    }
}

pub(super) fn current_group() -> Option<Group> {
    let pid = std::process::id();
    let process = Source::at(&format!("/proc/{pid}"), false)?;
    scope::read_group(&process, pid, |path| Source::at(path, true))
}

pub(super) fn system(cpu: bool, memory: bool, io: bool) -> Pressure {
    scope::read_system(cpu, memory, io, || Source::at("/proc/pressure", false))
}

#[cfg(test)]
mod tests {
    use super::scope::FILE_LIMIT;
    use super::*;

    #[test]
    fn directory_lookups_reject_links_and_multiple_components() {
        let Some(dir) = Source::at("/proc", false) else {
            return;
        };
        for name in ["", ".", "..", "self", "self/", "1/..", "1\0more"] {
            assert!(dir.text(name, FILE_LIMIT).is_none(), "{name:?}");
        }
        for path in [
            "/proc/self",
            "/proc/self/status",
            "/proc/../proc",
            "/proc//1",
        ] {
            assert!(Source::at(path, false).is_none(), "{path}");
        }
        let path = format!("/proc/{}", std::process::id());
        let process = Source::at(&path, false).expect("current pid directory");
        assert!(process.text("status", FILE_LIMIT).is_some());
        assert!(process.text("fd", FILE_LIMIT).is_none());
        assert!(Source::at(&path, true).is_none());
        assert!(child(&dir.dir, "invalid\0name", 0).is_none());
    }

    #[test]
    fn procfs_reads_respect_bounds_and_absent_names() {
        let Some(dir) = Source::at("/proc", false) else {
            return;
        };
        assert_eq!(dir.text("uptime", 0), None);
        assert_eq!(dir.text("self/status", FILE_LIMIT), None);
        assert_eq!(dir.text(".", FILE_LIMIT), None);
        assert!(Source::at("/proc", true).is_none());
        let _ = current_group();
    }
}
