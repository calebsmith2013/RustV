// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};

#[derive(Default)]
struct Files(RefCell<BTreeMap<String, VecDeque<String>>>);

impl Files {
    fn put(&self, name: &str, text: &str) {
        self.0
            .borrow_mut()
            .entry(name.to_owned())
            .or_default()
            .push_back(text.to_owned());
    }
}

impl Directory for Files {
    fn text(&self, file: &str, limit: usize) -> Option<String> {
        let mut table = self.0.borrow_mut();
        let choices = table.get_mut(file)?;
        let value = if choices.len() == 1 {
            choices.front()?.clone()
        } else {
            choices.pop_front()?
        };
        (value.len() <= limit).then_some(value)
    }
}

const MOUNTS: &str = r"12 1 0:5 / /all rw - cgroup2 cgroup rw
13 1 0:5 /course /part\040one ro - cgroup2 cgroup ro
14 1 0:5 /course/week /wrong rw - cgroup cgroup rw
";

fn process() -> Files {
    let proc = Files::default();
    proc.put("cgroup", "5:cpu:/legacy\n0::/course/week\n");
    proc.put("mountinfo", MOUNTS);
    proc
}

fn group() -> Files {
    let dir = Files::default();
    dir.put("cgroup.procs", "141\n41\n42\n");
    dir.put(
        "cpu.pressure",
        "some avg10=0.00 avg60=0.00 avg300=0.00 total=1\n",
    );
    dir.put("memory.max", "max\n");
    dir.put("memory.current", &"7".repeat(FILE_LIMIT + 1));
    dir.put("cpu.stat", &"x".repeat(FILE_LIMIT));
    dir
}

#[test]
fn prefers_specific_visible_mount_and_bounds_each_file() {
    let view = read_group(&process(), 41, |path| {
        assert_eq!(path, "/part one/week");
        Some(group())
    })
    .unwrap();
    assert!(view.p_non_root);
    assert!(view.p_pressure.p_cpu.unwrap().starts_with("some "));
    assert!(view.p_pressure.p_memory.is_none());
    assert!(view.p_pressure.p_io.is_none());
    assert!(view.p_memory_current.is_none());
    assert_eq!(view.p_memory_max.as_deref(), Some("max\n"));
    assert_eq!(view.p_cpu_stat.unwrap().len(), FILE_LIMIT);
}

#[test]
fn inaccessible_mount_and_pid_substrings_do_not_prove_membership() {
    assert!(read_group(&process(), 4, |_| Some(group())).is_none());
    let found = read_group(&process(), 41, |path| {
        (path == "/all/course/week").then(group)
    });
    assert!(found.is_some());
}

#[test]
fn migration_invalidates_both_pressure_and_limits() {
    let proc = process();
    proc.put("cgroup", "0::/course/next\n");
    let attempts = Cell::new(0);
    let result = read_group(&proc, 41, |_| {
        attempts.set(attempts.get() + 1);
        Some(group())
    });
    assert!(result.is_none());
    assert_eq!(attempts.get(), 1);
    assert!(read_group(&process(), 41, |_| {
        let dir = group();
        dir.put("cgroup.procs", "141\n42\n");
        Some(dir)
    })
    .is_none());
}

#[test]
fn root_and_exact_mounts_keep_their_scope() {
    let proc = Files::default();
    proc.put("cgroup", "0::/\n");
    proc.put("mountinfo", MOUNTS);
    let view = read_group(&proc, 41, |path| {
        assert_eq!(path, "/all");
        Some(group())
    })
    .unwrap();
    assert!(!view.p_non_root);
    assert_eq!(
        location("1 2 0:9 /x /a ro - cgroup2 a ro", "/x").unwrap().1,
        "/a"
    );
    assert!(location("1 2 0:9 /x /a ro - cgroup2 a ro", "/xyz").is_none());
    assert_eq!(mount_field(r"/a\134040b").as_deref(), Some(r"/a\040b"));
}

#[test]
fn malformed_paths_and_ambiguous_membership_are_unavailable() {
    for path in [
        "/x/../y", "/./x", "//x", "/x/", "relative", "/x\0", r"/x\011", r"/x\999",
    ] {
        assert!(mount_field(path).is_none(), "{path}");
    }
    for value in [
        "0::/x\n0::/y",
        "7:cpu:/legacy",
        "0::/../group",
        "0::relative",
    ] {
        let proc = Files::default();
        proc.put("cgroup", value);
        proc.put("mountinfo", MOUNTS);
        assert!(read_group::<Files>(&proc, 41, |_| panic!("unexpected lookup")).is_none());
    }
}

#[test]
fn candidate_budget_keeps_late_specific_roots_and_stable_ties() {
    let proc = Files::default();
    proc.put("cgroup", "0::/course/week\n");
    let mut table = String::new();
    for index in 0..32 {
        table.push_str(&format!(
            "{index} 1 0:5 / /all{index} rw - cgroup2 cgroup rw\n"
        ));
    }
    table.push_str("42 1 0:5 /course /specific ro - cgroup2 cgroup ro\n");
    proc.put("mountinfo", &table);
    let attempts = RefCell::new(Vec::new());
    assert!(read_group::<Files>(&proc, 41, |path| {
        attempts.borrow_mut().push(path.to_owned());
        None
    })
    .is_none());
    let attempts = attempts.into_inner();
    assert_eq!(attempts.len(), MAX_CANDIDATES);
    assert_eq!(attempts[0], "/specific/week");
    assert_eq!(attempts[1], "/all0/course/week");
    assert_eq!(attempts.last().unwrap(), "/all14/course/week");
}
