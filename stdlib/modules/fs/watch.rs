// SPDX-License-Identifier: GPL-3.0-only
//! Native filesystem notifications for dynamically reconciled watch roots.
#[cfg(any(target_os = "linux", target_os = "android"))]
#[path = "watch_linux.rs"]
mod backend;
#[cfg(windows)]
#[path = "watch_windows.rs"]
mod backend;
#[cfg(target_os = "macos")]
#[path = "watch_apple.rs"]
mod backend;
#[cfg(not(any(
    windows,
    target_os = "macos",
    target_os = "linux",
    target_os = "android"
)))]
#[path = "watch_poll.rs"]
mod backend;

// Exercise the portable backend on hosts that normally use a native stream.
#[cfg(all(
    test,
    any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_os = "android"
    )
))]
#[path = "watch_poll.rs"]
mod poll_test;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

mod queue {
    include!("watch_events.rs");
}
pub use queue::Change;
use queue::Events;

#[derive(Clone)]
pub struct Watcher {
    state: Arc<Mutex<backend::State>>,
    events: Arc<Events>,
}
pub async fn rv_watcher() -> Result<Watcher, String> {
    let events = Arc::new(Events::default());
    let state = backend::State::new(events.clone())?;
    Ok(Watcher {
        state: Arc::new(Mutex::new(state)),
        events,
    })
}

pub(super) async fn rv_install(
    w: Watcher,
    roots: rustv_std::RvMap<PathBuf, bool>,
) -> Result<bool, String> {
    rustv_std::worker(move || w.state.lock().unwrap().install(roots.into_map())).await
}

pub async fn rv_watch_change(w: Watcher, milliseconds: u64) -> bool {
    crate::task_clock::timeout(Duration::from_millis(milliseconds), w.events.take(true))
        .await
        .is_ok()
}

pub async fn rv_watch_next(w: Watcher, milliseconds: u64) -> Option<Change> {
    crate::task_clock::timeout(Duration::from_millis(milliseconds), w.events.take(false))
        .await
        .ok()
}
