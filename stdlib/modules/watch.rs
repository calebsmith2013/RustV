// SPDX-License-Identifier: GPL-3.0-only
//! Native filesystem notifications for dynamically reconciled watch roots.
use notify::{event::ModifyKind, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use rustv_std::RvList;
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Notify;

#[derive(Clone)]
pub struct Change {
    pub p_kind: String,
    pub p_paths: RvList<PathBuf>,
    pub p_message: String,
}

impl Change {
    fn rescan(message: String) -> Self {
        Self {
            p_kind: "rescan".into(),
            p_paths: RvList::from_vec(Vec::new()),
            p_message: message,
        }
    }

    fn from_event(event: notify::Result<notify::Event>) -> Option<Self> {
        let event = match event {
            Ok(event) if event.need_rescan() => {
                return Some(Self::rescan("platform requested a rescan".into()))
            }
            Ok(event) => event,
            Err(error) => return Some(Self::rescan(error.to_string())),
        };
        let kind = match event.kind {
            EventKind::Access(_) => return None,
            EventKind::Create(_) => "create",
            EventKind::Modify(ModifyKind::Name(_)) => "rename",
            EventKind::Modify(_) => "modify",
            EventKind::Remove(_) => "remove",
            _ => "other",
        };
        Some(Self {
            p_kind: kind.into(),
            p_paths: RvList::from_vec(event.paths),
            p_message: String::new(),
        })
    }
}

#[derive(Default)]
struct Events {
    queue: Mutex<VecDeque<Change>>,
    ready: Notify,
}

impl Events {
    fn push(&self, event: Change) {
        let mut queue = self.queue.lock().unwrap();
        if queue.len() == 256 {
            queue.clear();
            queue.push_back(Change::rescan("file event queue overflow".into()));
        } else {
            queue.push_back(event);
        }
        drop(queue);
        self.ready.notify_one();
    }

    async fn take(&self, coalesce: bool) -> Change {
        loop {
            {
                let mut queue = self.queue.lock().unwrap();
                if let Some(first) = queue.pop_front() {
                    if coalesce {
                        queue.clear();
                    } else if !queue.is_empty() {
                        self.ready.notify_one();
                    }
                    return first;
                }
            }
            self.ready.notified().await;
        }
    }
}

struct WatchState {
    watcher: RecommendedWatcher,
    paths: BTreeMap<PathBuf, bool>,
}
#[derive(Clone)]
pub struct Watcher {
    state: Arc<Mutex<WatchState>>,
    events: Arc<Events>,
}
pub async fn rv_watcher() -> Result<Watcher, String> {
    let events = Arc::new(Events::default());
    let signal = events.clone();
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Some(change) = Change::from_event(event) {
            signal.push(change);
        }
    })
    .map_err(|e| e.to_string())?;
    Ok(Watcher {
        state: Arc::new(Mutex::new(WatchState {
            watcher,
            paths: BTreeMap::new(),
        })),
        events,
    })
}
pub async fn rv_watch_paths(
    w: Watcher,
    recursive: RvList<PathBuf>,
    shallow: RvList<PathBuf>,
) -> Result<bool, String> {
    let mut desired = BTreeMap::new();
    for path in recursive.elements() {
        if desired
            .keys()
            .any(|parent: &PathBuf| path.starts_with(parent))
        {
            continue;
        }
        desired.retain(|existing, _| !existing.starts_with(&path));
        desired.insert(path, true);
    }
    for path in shallow.elements() {
        if !desired.keys().any(|parent| path.starts_with(parent)) {
            desired.insert(path, false);
        }
    }
    let mut state = w.state.lock().unwrap();
    let removed: Vec<_> = state
        .paths
        .iter()
        .filter(|(p, v)| desired.get(*p) != Some(*v))
        .map(|(p, _)| p.clone())
        .collect();
    for path in removed {
        let _ = state.watcher.unwatch(&path);
        state.paths.remove(&path);
    }
    for (path, recurse) in desired {
        if state.paths.contains_key(&path) {
            continue;
        }
        state
            .watcher
            .watch(
                &path,
                if recurse {
                    RecursiveMode::Recursive
                } else {
                    RecursiveMode::NonRecursive
                },
            )
            .map_err(|e| e.to_string())?;
        state.paths.insert(path, recurse);
    }
    Ok(!state.paths.is_empty())
}
pub async fn rv_watch_change(w: Watcher, milliseconds: u64) -> bool {
    tokio::time::timeout(Duration::from_millis(milliseconds), w.events.take(true))
        .await
        .is_ok()
}

pub async fn rv_watch_next(w: Watcher, milliseconds: u64) -> Option<Change> {
    tokio::time::timeout(Duration::from_millis(milliseconds), w.events.take(false))
        .await
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_consumer_gets_a_rescan_before_subsequent_edits() {
        let events = Events::default();
        let edited = || {
            Change::from_event(Ok(notify::Event::new(EventKind::Create(
                notify::event::CreateKind::File,
            ))
            .add_path("app.rv".into())))
            .unwrap()
        };
        for _ in 0..258 {
            events.push(edited());
        }
        rustv_std::block_on(async {
            let first = events.take(false).await;
            assert_eq!(first.p_kind, "rescan");
            assert!(first.p_message.contains("overflow"));
            let second = events.take(false).await;
            assert_eq!(second.p_kind, "create");
            assert_eq!(second.p_paths.len(), 1);
            assert!(events.queue.lock().unwrap().is_empty());
            events.push(edited());
            events.push(edited());
            events.take(true).await;
            assert!(events.queue.lock().unwrap().is_empty());
        });
    }
}
