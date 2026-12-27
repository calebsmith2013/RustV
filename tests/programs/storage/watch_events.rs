// SPDX-License-Identifier: GPL-3.0-only
//! Exercise every part of the watcher that can run on the build host.
#[path = "watch_linux.rs"]
mod linux;
#[path = "../../../stdlib/modules/fs/watch_events.rs"]
mod queue;

// Run the snapshot worker on every host, including the BSD kqueue backend.
use queue::{Change, Events};
use rustv_modules::fs;
mod native_core {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/native_core.rs"));
}
#[path = "../../../stdlib/modules/fs/watch_poll.rs"]
mod snapshot;
