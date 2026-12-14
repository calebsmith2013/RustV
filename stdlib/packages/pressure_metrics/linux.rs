// SPDX-License-Identifier: GPL-3.0-only
//! Native input for the process and system views. File descriptors keep
//! later reads relative to the selected directory throughout a sample.
use super::scope::{self, Directory, FILE_LIMIT};
use super::{Group, Pressure};
use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd};

struct Source {
    dir: File,
    kind: libc::c_long,
}

fn filesystem(file: &File) -> Option<libc::c_long> {
    let mut stat = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: fstatfs fills the entire record on success. The descriptor
    // belongs to a borrowed, open file throughout the call.
    unsafe {
        if libc::fstatfs(file.as_raw_fd(), stat.as_mut_ptr()) != 0 {
            return None;
        }
        Some(stat.assume_init().f_type)
    }
}

fn child(parent: &File, part: &str, mode: libc::c_int) -> Option<File> {
    if matches!(part, "" | "." | "..") || part.contains('/') {
        return None;
    }
    let part = CString::new(part).ok()?;
    let flags = mode | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    // SAFETY: the component is NUL terminated and neither call site
    // passes a create flag. Only an owned successful descriptor escapes.
    unsafe {
        let fd = libc::openat(parent.as_raw_fd(), part.as_ptr(), flags);
        (fd >= 0).then(|| File::from_raw_fd(fd))
    }
}

impl Source {
    fn at(path: &str, kind: libc::c_long) -> Option<Self> {
        let mut dir = File::open("/").ok()?;
        if path != "/" {
            for part in path.strip_prefix('/')?.split('/') {
                dir = child(&dir, part, libc::O_PATH | libc::O_DIRECTORY)?;
            }
        }
        (filesystem(&dir)? == kind).then_some(Self { dir, kind })
    }
}

impl Directory for Source {
    fn text(&self, name: &str, limit: usize) -> Option<String> {
        let file = child(&self.dir, name, libc::O_RDONLY | libc::O_NONBLOCK)?;
        if filesystem(&file)? != self.kind || !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut text = String::new();
        file.take(limit as u64 + 1).read_to_string(&mut text).ok()?;
        (text.len() <= limit).then_some(text)
    }
}

pub(super) fn current_group() -> Option<Group> {
    let pid = std::process::id();
    let process = Source::at(&format!("/proc/{pid}"), libc::PROC_SUPER_MAGIC)?;
    scope::read_group(&process, pid, |path| {
        Source::at(path, libc::CGROUP2_SUPER_MAGIC)
    })
}

pub(super) fn system(cpu: bool, memory: bool, io: bool) -> Pressure {
    if !(cpu || memory || io) {
        return Pressure::default();
    }
    let Some(dir) = Source::at("/proc/pressure", libc::PROC_SUPER_MAGIC) else {
        return Pressure::default();
    };
    let read = |requested: bool, name| {
        if requested {
            dir.text(name, FILE_LIMIT)
        } else {
            None
        }
    };
    Pressure {
        p_cpu: read(cpu, "cpu"),
        p_memory: read(memory, "memory"),
        p_io: read(io, "io"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procfs_reads_respect_bounds_and_absent_names() {
        let Some(dir) = Source::at("/proc", libc::PROC_SUPER_MAGIC) else {
            return;
        };
        assert_eq!(dir.text("uptime", 0), None);
        assert_eq!(dir.text("self/status", FILE_LIMIT), None);
        assert_eq!(dir.text(".", FILE_LIMIT), None);
        assert!(Source::at("/proc", libc::CGROUP2_SUPER_MAGIC).is_none());
        let _ = current_group();
    }
}
