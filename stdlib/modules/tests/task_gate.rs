// SPDX-License-Identifier: GPL-3.0-only
use super::task_gate::{Mutex, Semaphore};
use std::{
    future::Future,
    pin::Pin,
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

impl Signal {
    fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

fn poll<F: Future>(job: &mut Pin<Box<F>>, signal: &Arc<Signal>) -> Poll<F::Output> {
    let waker = Waker::from(signal.clone());
    job.as_mut().poll(&mut Context::from_waker(&waker))
}

fn done<T>(result: Poll<T>) -> T {
    let Poll::Ready(value) = result else {
        panic!("operation unexpectedly pending")
    };
    value
}

#[test]
fn reservations_are_independent_and_never_bypassed() {
    let gate = Arc::new(Semaphore::new(2));
    let request = || Box::pin(gate.clone().acquire_owned());
    let old = Arc::new(Signal::default());
    let first = Arc::new(Signal::default());
    let second = Arc::new(Signal::default());
    let last = Arc::new(Signal::default());
    let a = done(poll(&mut request(), &old)).unwrap();
    let b = done(poll(&mut request(), &old)).unwrap();
    let (mut c, mut d, mut e) = (request(), request(), request());
    assert!(poll(&mut c, &old).is_pending());
    assert!(poll(&mut d, &second).is_pending());
    assert!(poll(&mut c, &first).is_pending());
    drop(a);
    assert_eq!((first.count(), second.count(), old.count()), (1, 0, 0));
    drop(b);
    assert_eq!(second.count(), 1);
    assert!(poll(&mut e, &last).is_pending());
    let d = done(poll(&mut d, &second)).unwrap();
    assert!(poll(&mut e, &last).is_pending());
    // Every waiter had a reservation when e arrived. Reusing the
    // first ticket here would silently lose a permit.
    drop(c);
    assert_eq!(last.count(), 1);
    let e = done(poll(&mut e, &last)).unwrap();
    assert!(poll(&mut request(), &old).is_pending());
    drop((d, e));
    let a = done(poll(&mut request(), &old)).unwrap();
    let b = done(poll(&mut request(), &old)).unwrap();
    assert!(poll(&mut request(), &old).is_pending());
    drop((a, b));
}

#[test]
fn repeated_close_rejects_both_reserved_and_parked_tasks() {
    let gate = Arc::new(Semaphore::new(1));
    let request = || Box::pin(gate.clone().acquire_owned());
    let signal = Arc::new(Signal::default());
    let permit = done(poll(&mut request(), &signal)).unwrap();
    let (mut a, mut b, mut c) = (request(), request(), request());
    assert!(poll(&mut a, &signal).is_pending());
    assert!(poll(&mut b, &signal).is_pending());
    assert!(poll(&mut c, &signal).is_pending());
    drop(b);
    assert_eq!(signal.count(), 0);
    drop(permit);
    assert_eq!(signal.count(), 1);
    gate.close();
    gate.close();
    assert_eq!(signal.count(), 2);
    assert!(done(poll(&mut a, &signal)).is_none());
    assert!(done(poll(&mut c, &signal)).is_none());
    assert!(done(poll(&mut request(), &signal)).is_none());
}

#[test]
fn a_cancelled_lock_hands_off_the_original_value() {
    let lock = Mutex::new(String::from("A"));
    let mut held = lock.try_lock().unwrap();
    held.push('B');
    let signal = Arc::new(Signal::default());
    let mut a = Box::pin(lock.lock());
    let mut b = Box::pin(lock.lock());
    assert!(poll(&mut a, &signal).is_pending());
    assert!(poll(&mut b, &signal).is_pending());
    drop(held);
    assert!(lock.try_lock().is_none());
    assert_eq!(signal.count(), 1);
    drop(a);
    assert_eq!(signal.count(), 2);
    assert!(lock.try_lock().is_none());
    let mut guard = done(poll(&mut b, &signal));
    assert_eq!(&*guard, "AB");
    guard.push('C');
    drop((b, guard));
    assert_eq!(lock.into_inner(), "ABC");
}

#[test]
fn callbacks_may_reenter_after_a_handoff() {
    struct Reenter(Arc<Mutex<usize>>, AtomicUsize);
    impl Wake for Reenter {
        fn wake(self: Arc<Self>) {
            assert!(self.0.try_lock().is_none());
            self.1.fetch_add(1, Ordering::SeqCst);
        }
    }
    let lock = Arc::new(Mutex::new(0usize));
    let held = lock.try_lock().unwrap();
    let task = Arc::new(Reenter(lock.clone(), AtomicUsize::new(0)));
    let mut wait = Box::pin(lock.lock());
    let waker = Waker::from(task.clone());
    assert!(wait
        .as_mut()
        .poll(&mut Context::from_waker(&waker))
        .is_pending());
    drop(held);
    assert_eq!(task.1.load(Ordering::SeqCst), 1);
    drop(wait);
    assert!(lock.try_lock().is_some());
}

#[test]
fn bounded_notifications_preserve_bursts_and_coalesce_surplus() {
    let ready = Semaphore::empty(2);
    let start = || Box::pin(ready.enter());
    let signal = Arc::new(Signal::default());
    for _ in 0..10 {
        ready.release();
    }
    assert!(done(poll(&mut start(), &signal)));
    assert!(done(poll(&mut start(), &signal)));
    let (mut a, mut b, mut c) = (start(), start(), start());
    assert!(poll(&mut a, &signal).is_pending());
    assert!(poll(&mut b, &signal).is_pending());
    assert!(poll(&mut c, &signal).is_pending());
    ready.release();
    ready.release();
    assert_eq!(signal.count(), 2);
    assert!(done(poll(&mut b, &signal)));
    drop(a);
    assert_eq!(signal.count(), 3);
    assert!(done(poll(&mut c, &signal)));
    assert!(poll(&mut start(), &signal).is_pending());
    ready.close();
    ready.release();
    assert!(!done(poll(&mut start(), &signal)));
}
