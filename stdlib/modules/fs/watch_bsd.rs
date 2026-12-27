// SPDX-License-Identifier: GPL-3.0-only
//! Wake the RustV directory comparison on BSD vnode notifications.
use super::*;
use std::{
    fs::File,
    io,
    os::{
        fd::{AsFd, AsRawFd},
        unix::fs::OpenOptionsExt,
    },
    time::Instant,
};

#[path = "kqueue.rs"]
mod kqueue;

// Drop the kqueue before any file descriptors registered with it.
struct Monitor {
    queue: kqueue::Queue,
    files: BTreeMap<usize, (File, PathBuf)>,
    filter: u64,
}

impl Monitor {
    fn open_all(seen: &Snapshot) -> Option<Self> {
        let paths = seen.as_map();
        let plan = rustv::rv__vnode_plan(paths.len() as u64, cfg!(target_os = "netbsd"))?;
        let mut monitor = Self {
            queue: kqueue::Queue::open().ok()?,
            files: BTreeMap::new(),
            filter: plan.p_filter,
        };
        for (path, info) in paths {
            if !rustv::rv__vnode_target(info.p_mode) {
                return None;
            }
            let file = File::options()
                .read(true)
                .custom_flags(plan.p_opens as i32)
                .open(path)
                .ok()?;
            monitor
                .queue
                .add(file.as_fd(), plan.p_filter, plan.p_changes, plan.p_notes)
                .ok()?;
            monitor
                .files
                .insert(file.as_raw_fd() as usize, (file, path.clone()));
        }
        Some(monitor)
    }

    fn wait(&self, stop: &AtomicBool) -> io::Result<Option<PathBuf>> {
        let start = Instant::now();
        loop {
            let millis = rustv::rv__vnode_slice(
                start.elapsed().as_millis() as u64,
                stop.load(Ordering::Acquire),
            );
            if millis == 0 {
                return Ok(None);
            }
            if let Some((fd, filter, flags)) = self.queue.read(millis)? {
                if !rustv::rv__vnode_hint(self.filter, filter, flags).map_err(io::Error::other)? {
                    return Ok(None);
                }
                return Ok(self.files.get(&fd).map(|(_, path)| path.clone()));
            }
        }
    }
}

pub(super) struct Wake(Option<Monitor>);

impl Wake {
    pub(super) fn arm(seen: &Snapshot) -> Self {
        Self(Monitor::open_all(seen))
    }

    pub(super) fn wait(&mut self, stop: &AtomicBool) -> Option<PathBuf> {
        if let Some(monitor) = &self.0 {
            if let Ok(hint) = monitor.wait(stop) {
                return hint;
            }
            self.0 = None;
        }
        thread::park_timeout(Duration::from_millis(200));
        None
    }
}

#[test]
fn vnode_notifications_wake_the_registered_file() {
    rustv_std::block_on(async {
        let tmp = crate::fs::rv_temporary().await.unwrap();
        let path = tmp.p_path.join("vnode");
        std::fs::write(&path, b"before").unwrap();
        let roots = BTreeMap::from([(path.clone(), false)]);
        let snapshot = rustv::rv_snapshot(roots.into(), true).unwrap();
        let monitor = Monitor::open_all(&snapshot).expect("kqueue registration");
        assert_eq!(monitor.wait(&AtomicBool::new(true)).unwrap(), None);
        std::fs::write(&path, b"after").unwrap();
        let hint = monitor.wait(&AtomicBool::new(false)).unwrap();
        assert_eq!(hint, Some(path));
    });
}
