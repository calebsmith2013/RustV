// SPDX-License-Identifier: GPL-3.0-only
// Bounded event delivery shared by individual and coalescing readers.
use rustv_std::RvList;
use std::{path::PathBuf, sync::Mutex};
use crate::task_gate::Semaphore;

include!(concat!(env!("RUSTV_CORE_DIR"), "/watch_queue.rs"));

#[derive(Clone)]
pub struct Change {
    pub p_kind: String,
    pub p_paths: RvList<PathBuf>,
    pub p_message: String,
}

impl Change {
    pub(crate) fn rescan(message: String) -> Self {
        Self {
            p_kind: "rescan".into(),
            p_paths: RvList::from_vec(Vec::new()),
            p_message: message,
        }
    }
}

pub(crate) struct Events {
    // Allocate the two stacks on the first edit. Move the queue into
    // RustV while holding the lock so unique lists can reuse their storage.
    queue: Mutex<Option<rustv::rv__Events<Change>>>,
    ready: Semaphore,
}

impl Default for Events {
    fn default() -> Self {
        Self { queue: Mutex::default(), ready: Semaphore::empty(1) }
    }
}

impl Events {
    pub(crate) fn push(&self, event: Change) {
        let mut queue = self.queue.lock().unwrap();
        let pending = queue.take().unwrap_or_else(rustv::rv_watcher);
        let mut change = Some(event);
        *queue = Some(rustv::rv__enqueue(
            pending,
            || change.take().expect("a single new event"),
            Change::rescan,
        ));
        drop(queue);
        self.ready.release();
    }

    pub(crate) async fn take(&self, coalesce: bool) -> Change {
        loop {
            {
                let mut queue = self.queue.lock().unwrap();
                if let Some(pending) = queue.take() {
                    let (first, rest, more) = if coalesce {
                        rustv::rv_watch_change(pending)
                    } else {
                        rustv::rv_watch_next(pending)
                    };
                    if more {
                        *queue = Some(rest);
                    }
                    drop(queue);
                    if more {
                        self.ready.release();
                    }
                    if let Some(first) = first {
                        return first;
                    }
                }
            }
            self.ready.enter().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_a_queue_does_not_clone_the_unread_events() {
        struct Item(usize);
        impl Clone for Item {
            fn clone(&self) -> Self {
                panic!("cloned a pending notification")
            }
        }
        let mut items = rustv::rv_watcher();
        for n in 0..256 {
            items = rustv::rv__enqueue(items, || Item(n), |_| unreachable!());
        }
        for n in 0..256 {
            let (event, rest, more) = rustv::rv_watch_next(items);
            assert_eq!(event.unwrap().0, n);
            assert_eq!(more, n < 255);
            items = rest;
        }
    }

    #[test]
    fn a_slow_consumer_gets_a_rescan_before_subsequent_edits() {
        let events = Events::default();
        let edited = || Change {
            p_kind: "create".into(),
            p_paths: RvList::from_vec(vec!["app.rv".into()]),
            p_message: String::new(),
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
            assert!(events.queue.lock().unwrap().is_none());
            events.push(edited());
            events.push(edited());
            events.take(true).await;
            assert!(events.queue.lock().unwrap().is_none());
        });
    }
}
