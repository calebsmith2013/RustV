// SPDX-License-Identifier: GPL-3.0-only
//! Coalesced native filesystem notifications for dynamically reconciled watch roots.
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use rustv_std::RvList;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

struct WatchState {
    watcher: RecommendedWatcher,
    paths: BTreeMap<PathBuf, bool>,
}
#[derive(Clone)]
pub struct Watcher {
    state: Arc<Mutex<WatchState>>,
    changed: Arc<tokio::sync::Notify>,
}
pub async fn rv_watcher() -> Result<Watcher, String> {
    let changed = Arc::new(tokio::sync::Notify::new());
    let signal = changed.clone();
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|event| !matches!(event.kind, EventKind::Access(_))) {
            signal.notify_one();
        }
    })
    .map_err(|e| e.to_string())?;
    Ok(Watcher {
        state: Arc::new(Mutex::new(WatchState {
            watcher,
            paths: BTreeMap::new(),
        })),
        changed,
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
    tokio::time::timeout(Duration::from_millis(milliseconds), w.changed.notified())
        .await
        .is_ok()
}
