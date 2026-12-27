// SPDX-License-Identifier: GPL-3.0-only
use super::{active, drive, Signal};
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Poll, Waker};

#[test]
fn nested_runs_and_unwinding_restore_the_caller() {
    assert!(!active());
    let result = drive(async {
        assert!(active());
        let original = Rc::new(String::from("pinned"));
        let pointer = Rc::as_ptr(&original);
        let nested = drive(async {
            assert!(active());
            original
        });
        assert_eq!(Rc::as_ptr(&nested), pointer);
        let panic = std::panic::catch_unwind(|| {
            drive(async {
                panic!("interrupted");
            })
        });
        assert!(panic.is_err());
        assert!(active());
        assert!(!std::thread::spawn(active).join().unwrap());
        nested
    });
    assert_eq!(result.as_str(), "pinned");
    assert!(!active());
    let panic = std::panic::catch_unwind(|| {
        drive(async {
            panic!("outer");
        })
    });
    assert!(panic.is_err());
    assert!(!active());
}

#[test]
fn wake_during_poll_cannot_be_lost_or_inherited_by_another_run() {
    let mut count = 0;
    let held = drive(std::future::poll_fn(|cx| {
        count += 1;
        cx.waker().wake_by_ref();
        if count == 1 {
            return Poll::Pending;
        }
        Poll::Ready(cx.waker().clone())
    }));
    assert_eq!(count, 2);
    drive(std::future::poll_fn(|cx| {
        assert!(!cx.waker().will_wake(&held));
        held.wake_by_ref();
        Poll::Ready(())
    }));
}

#[test]
fn repeated_wakes_coalesce_until_observed() {
    let signal = Arc::new(Signal::default());
    let waker = Waker::from(signal.clone());
    waker.wake_by_ref();
    waker.wake();
    assert!(signal.wait());
    assert!(!*signal.pending.lock().unwrap());
}
