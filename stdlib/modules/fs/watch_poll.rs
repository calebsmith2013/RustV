// SPDX-License-Identifier: GPL-3.0-only
//! File metadata and worker lifetime for core/fs/watch_snapshot.rv.
use super::{Change, Events};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

include!(concat!(env!("RUSTV_CORE_DIR"), "/watch_snapshot.rs"));

type Snapshot = rustv::RvMap<PathBuf, rustv::rv_Stamp>;

mod host {
    use super::{
        rustv::{rv_Stamp, RvList},
        PathBuf,
    };
    use std::{fs, io};
    pub(super) fn rv_observe(name: PathBuf, selected: bool) -> Result<Option<rv_Stamp>, String> {
        let result = if selected {
            fs::metadata(&name)
        } else {
            fs::symlink_metadata(&name)
        };
        let info = match result {
            Ok(info) => info,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(None)
            }
            Err(e) => return Err(format!("{}: {e}", name.display())),
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Ok(Some(rv_Stamp(
                info.dev(),
                info.ino(),
                info.nlink(),
                info.len(),
                info.mtime() as u64,
                info.mtime_nsec() as u64,
                info.ctime() as u64,
                info.ctime_nsec() as u64,
                info.mode().into(),
                info.is_dir(),
            )))
        }
        #[cfg(not(unix))]
        {
            let modified = info
                .modified()
                .ok()
                .map(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_else(|e| e.duration())
                })
                .unwrap_or_default();
            Ok(Some(rv_Stamp(
                0,
                0,
                0,
                info.len(),
                modified.as_secs(),
                modified.subsec_nanos().into(),
                0,
                0,
                info.permissions().readonly().into(),
                info.is_dir(),
            )))
        }
    }
    pub(super) fn rv_children(name: PathBuf) -> Result<RvList<PathBuf>, String> {
        let reader = match fs::read_dir(&name) {
            Ok(items) => items,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(RvList::new(vec![]))
            }
            Err(e) => return Err(format!("{}: {e}", name.display())),
        };
        let items = reader
            .map(|entry| entry.map(|e| e.path()))
            .collect::<io::Result<Vec<_>>>()
            .map_err(|e| format!("{}: {e}", name.display()))?;
        Ok(RvList::new(items))
    }
}

#[cfg(any(
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
))]
#[path = "watch_bsd.rs"]
mod native;
#[cfg(not(any(
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
)))]
mod native {
    use super::*;
    pub(super) struct Wake;
    impl Wake {
        pub(super) fn arm(_seen: &Snapshot) -> Self {
            Self
        }
        pub(super) fn wait(&mut self, _stop: &AtomicBool) -> Option<PathBuf> {
            thread::park_timeout(Duration::from_millis(200));
            None
        }
    }
}

struct Reader {
    stop: Arc<AtomicBool>,
    worker: thread::JoinHandle<()>,
}
impl Reader {
    fn close(self) {
        self.stop.store(true, Ordering::Release);
        self.worker.thread().unpark();
        let _ = self.worker.join();
    }
}

pub(super) struct State {
    roots: rustv::RvMap<PathBuf, bool>,
    events: Arc<Events>,
    reader: Option<Reader>,
}
impl State {
    pub(super) fn new(events: Arc<Events>) -> Result<Self, String> {
        Ok(Self {
            roots: BTreeMap::new().into(),
            events,
            reader: None,
        })
    }
    pub(super) fn install(&mut self, paths: BTreeMap<PathBuf, bool>) -> Result<bool, String> {
        if paths.is_empty() {
            if let Some(reader) = self.reader.take() {
                reader.close();
            }
            self.roots = paths.into();
            return Ok(false);
        }
        if self.roots.as_map() == &paths
            && self
                .reader
                .as_ref()
                .is_some_and(|r| !r.stop.load(Ordering::Acquire) && !r.worker.is_finished())
        {
            return Ok(true);
        }
        let roots = rustv::RvMap::from(paths);
        let before = rustv::rv_snapshot(roots.clone(), true)?;
        let mut wake = Some(native::Wake::arm(&before));
        let stop = Arc::new(AtomicBool::new(false));
        let closing = stop.clone();
        let events = self.events.clone();
        let desired = roots.clone();
        let worker = thread::Builder::new()
            .name("rustv-watch".into())
            .spawn(move || {
                let result = rustv::rv__watch_snapshots(
                    before,
                    || closing.load(Ordering::Acquire),
                    |command| match command {
                        rustv::rv__WatchCommand::v_Wait => {
                            wake.as_mut().expect("watch armed").wait(&closing)
                        }
                        rustv::rv__WatchCommand::v_Replace(seen) => {
                            drop(wake.take());
                            wake = Some(native::Wake::arm(&seen));
                            None
                        }
                    },
                    || rustv::rv_snapshot(desired.clone(), false),
                    |kind, paths, message| {
                        events.push(Change {
                            p_kind: kind,
                            p_paths: rustv_std::RvList::from_shared(paths.into_shared()),
                            p_message: message,
                        });
                    },
                );
                if let Err(reason) = result {
                    closing.store(true, Ordering::Release);
                    events.push(Change::rescan(reason));
                }
            })
            .map_err(|e| e.to_string())?;
        if let Some(old) = self.reader.replace(Reader { stop, worker }) {
            old.close();
        }
        self.roots = roots;
        Ok(true)
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(reader) = self.reader.take() {
            reader.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    async fn next(events: &Events, name: &Path) -> Change {
        crate::task_clock::timeout(Duration::from_secs(5), async {
            loop {
                let item = events.take(false).await;
                assert_ne!(item.p_kind, "rescan", "{}", item.p_message);
                if item.p_paths.as_slice().iter().any(|p| p == name) {
                    return item;
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("no event for {name:?}"))
    }

    #[test]
    fn observe_edits_across_root_changes() {
        rustv_std::block_on(async {
            let tmp = crate::fs::rv_temporary().await.unwrap();
            let top = tmp.p_path.join("tree");
            let nested = top.join("sub");
            fs::create_dir_all(&nested).unwrap();
            #[cfg(unix)]
            let file = {
                use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
                std::os::unix::fs::symlink(&top, nested.join("up")).unwrap();
                nested.join(OsStr::from_bytes(b"name-\xff"))
            };
            #[cfg(not(unix))]
            let file = nested.join("name");
            let events = Arc::new(Events::default());
            let mut state = State::new(events.clone()).unwrap();
            let roots = BTreeMap::from([(top.clone(), true)]);
            assert!(state.install(roots.clone()).unwrap());
            fs::write(&file, "first").unwrap();
            assert!(state.install(roots).unwrap());
            assert_eq!(next(&events, &file).await.p_kind, "create");
            let invalid = BTreeMap::from([(top.join("absent"), true)]);
            assert!(state.install(invalid).is_err());
            fs::write(&file, "longer text").unwrap();
            assert_eq!(next(&events, &file).await.p_kind, "modify");
            let to = nested.join("renamed");
            fs::rename(&file, &to).unwrap();
            let changed = next(&events, &to).await;
            #[cfg(unix)]
            {
                assert_eq!(changed.p_kind, "rename");
                assert_eq!(changed.p_paths.as_slice(), &[file, to.clone()]);
            }
            #[cfg(not(unix))]
            assert_eq!(changed.p_kind, "create");
            let roots = BTreeMap::from([(to.clone(), false)]);
            assert!(state.install(roots).unwrap());
            fs::remove_file(&to).unwrap();
            assert_eq!(next(&events, &to).await.p_kind, "remove");
            assert!(!state.install(BTreeMap::new()).unwrap());
        });
    }
}
