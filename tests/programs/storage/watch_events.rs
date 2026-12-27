// SPDX-License-Identifier: GPL-3.0-only
//! Exercise every part of the watcher that can run on the build host.
#[path = "watch_linux.rs"]
mod linux;
mod queue {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_watch_events.rs"));
}

// Run the snapshot worker on every host, including the BSD kqueue backend.
use queue::{Change, Events};
use rustv_modules::{fs, task_clock};

// The watcher uses crate-local semaphore operations. Compile the same
// RustV modules here so the test keeps the SDK's visibility boundaries.
#[allow(dead_code)]
mod task_cache {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_cache.rs"));
}
#[allow(dead_code)]
mod task_gate {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_gate.rs"));
}
mod native_core {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/native_core.rs"));
}
mod snapshot {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_watch_poll.rs"));
}

// Model a watch timeout on either side of delivery. Check the actual
// wakeup before polling the next reader, which could otherwise find an
// event left in the queue and hide a lost notification.
#[test]
fn cancelled_reader_passes_the_notification_to_the_next_reader() {
    use std::{
        future::Future,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
        task::{Context, Poll, Wake, Waker},
    };

    #[derive(Default)]
    struct Signal(AtomicUsize);
    impl Wake for Signal {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    for first_mode in [false, true] {
        for next_mode in [false, true] {
            for delivered in [false, true] {
                let events = Events::default();
                let first = Arc::new(Signal::default());
                let next = Arc::new(Signal::default());
                let first_waker = Waker::from(first.clone());
                let next_waker = Waker::from(next.clone());
                let mut first_cx = Context::from_waker(&first_waker);
                let mut next_cx = Context::from_waker(&next_waker);
                let mut cancelled = Box::pin(events.take(first_mode));
                let mut waiting = Box::pin(events.take(next_mode));
                assert!(cancelled.as_mut().poll(&mut first_cx).is_pending());
                assert!(waiting.as_mut().poll(&mut next_cx).is_pending());

                let report = || events.push(Change::rescan("once".into()));
                if delivered {
                    report();
                    assert_eq!(first.0.load(Ordering::SeqCst), 1);
                    assert_eq!(next.0.load(Ordering::SeqCst), 0);
                }
                drop(cancelled);
                if !delivered {
                    report();
                    assert_eq!(first.0.load(Ordering::SeqCst), 0);
                }
                assert_eq!(next.0.load(Ordering::SeqCst), 1);
                let Poll::Ready(item) = waiting.as_mut().poll(&mut next_cx) else {
                    panic!("the pending event was lost");
                };
                assert_eq!(item.p_message, "once");
                let mut empty = std::pin::pin!(events.take(false));
                assert!(empty.as_mut().poll(&mut next_cx).is_pending());
            }
        }
    }
}
