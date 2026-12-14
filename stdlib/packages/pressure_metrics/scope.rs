// SPDX-License-Identifier: GPL-3.0-only
//! Resolve the calling process's unified hierarchy in its own mount view.
//! Keep mount selection independent of native calls for fixture tests.
use super::{Group, Pressure};

pub(super) const FILE_LIMIT: usize = 16 * 1024;
const MEMBERSHIP_LIMIT: usize = 64 * 1024;
const MOUNTS_LIMIT: usize = 256 * 1024;
const MAX_CANDIDATES: usize = 16;

pub(super) trait Directory {
    fn text(&self, file: &str, limit: usize) -> Option<String>;
}

fn valid(path: &str) -> bool {
    path == "/"
        || path.strip_prefix('/').is_some_and(|rest| {
            rest.split('/')
                .all(|name| !matches!(name, "" | "." | "..") && !name.chars().any(char::is_control))
        })
}

fn mount_field(raw: &str) -> Option<String> {
    // The kernel escapes space, tab, newline and backslash. Reject
    // control characters and decode each escaped backslash only once.
    let mut parts = raw.split('\\');
    let mut path = parts.next()?.to_owned();
    for part in parts {
        if let Some(tail) = part.strip_prefix("040") {
            path.push(' ');
            path.push_str(tail);
        } else {
            path.push('\\');
            path.push_str(part.strip_prefix("134")?);
        }
    }
    valid(&path).then_some(path)
}

fn location(row: &str, member: &str) -> Option<(usize, String)> {
    let (mount, fs) = row.split_once(" - ")?;
    if fs.split_ascii_whitespace().next()? != "cgroup2" {
        return None;
    }
    let mut fields = mount.split_ascii_whitespace().skip(3);
    let root = mount_field(fields.next()?)?;
    let mut path = mount_field(fields.next()?)?;
    fields.next()?; // Require the per-mount options field.

    // Check whole components. A mount rooted at /app cannot cover /apple.
    let rest = member.strip_prefix(root.trim_end_matches('/'))?;
    if !rest.is_empty() && rest != "/" {
        if !rest.starts_with('/') {
            return None;
        }
        if path == "/" {
            path.clear();
        }
        path.push_str(rest);
    }
    Some((root.len(), path))
}

pub(super) fn read_group<D: Directory>(
    process: &impl Directory,
    pid: u32,
    open: impl Fn(&str) -> Option<D>,
) -> Option<Group> {
    let membership = process.text("cgroup", MEMBERSHIP_LIMIT)?;
    let mut unified = membership
        .lines()
        .filter_map(|line| line.strip_prefix("0::"));
    let member = unified.next()?;
    if unified.next().is_some() || !valid(member) {
        return None;
    }
    let table = process.text("mountinfo", MOUNTS_LIMIT)?;
    // Only retain the most specific visible roots. Equal roots keep the
    // order of the mount table. A long member path is copied at most
    // MAX_CANDIDATES times into the retained list.
    let mut candidates: Vec<(usize, String)> = Vec::with_capacity(MAX_CANDIDATES);
    for row in table.lines().take(4096) {
        let Some(candidate) = location(row, member) else {
            continue;
        };
        let index = candidates.partition_point(|(depth, _)| *depth >= candidate.0);
        if index < MAX_CANDIDATES {
            if candidates.len() == MAX_CANDIDATES {
                candidates.pop();
            }
            candidates.insert(index, candidate);
        }
    }
    let pid = pid.to_string();
    for (_, path) in candidates {
        let Some(dir) = open(&path) else { continue };
        let read = |name| dir.text(name, FILE_LIMIT);
        let present =
            || read("cgroup.procs").is_some_and(|rows| rows.lines().any(|row| row == pid));
        if !present() {
            continue;
        }
        let group = Group {
            p_non_root: member != "/",
            p_pressure: Pressure {
                p_cpu: read("cpu.pressure"),
                p_memory: read("memory.pressure"),
                p_io: read("io.pressure"),
            },
            p_memory_current: read("memory.current"),
            p_memory_max: read("memory.max"),
            p_cpu_max: read("cpu.max"),
            p_cpu_stat: read("cpu.stat"),
        };
        // Re-read both views. In particular, a move must not make us
        // silently substitute a wider mount after a partially read group.
        if process.text("cgroup", MEMBERSHIP_LIMIT)? != membership || !present() {
            return None;
        }
        return Some(group);
    }
    None
}

#[cfg(test)]
mod tests;
