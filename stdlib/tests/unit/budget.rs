// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::task::{Wake, Waker};

#[derive(Default)]
struct Signal(AtomicUsize);
impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn sleeping_does_not_spend_a_turn_and_exhaustion_wakes_the_task_once() {
    let signal = Arc::<Signal>::default();
    let wake = Waker::from(signal.clone());
    let mut cx = Context::from_waker(&wake);
    let mut probes = 0;
    super::super::serial_driver::drive(poll_fn(|_| {
        for _ in 0..3 * policy::rv__turn_budget() {
            assert_eq!(attempt(&mut cx, |_| Poll::<()>::Pending), Poll::Pending);
        }
        for _ in 0..policy::rv__turn_budget() {
            assert!(has_budget_remaining());
            assert_eq!(attempt(&mut cx, |_| Poll::Ready(7)), Poll::Ready(7));
        }
        assert!(!has_budget_remaining());
        assert_eq!(
            attempt(&mut cx, |_| panic!("job ran too early")),
            Poll::<()>::Pending
        );
        assert_eq!(signal.0.load(Ordering::SeqCst), 1);
        let mut job = std::pin::pin!(unconstrained(poll_fn(|_| {
            assert!(has_budget_remaining());
            probes += 1;
            if probes == 2 {
                Poll::Ready(19)
            } else {
                Poll::Pending
            }
        })));
        assert!(job.as_mut().poll(&mut cx).is_pending());
        assert!(!has_budget_remaining());
        assert_eq!(job.as_mut().poll(&mut cx), Poll::Ready(19));
        assert!(!has_budget_remaining());
        Poll::Ready(())
    }));
    assert_eq!(probes, 2);
    assert_eq!(LEFT.get(), None);
}

#[test]
fn next_poll_renews_the_allowance_and_nested_panics_restore_the_parent() {
    let mut polls = 0;
    super::super::children::drive(poll_fn(|cx| {
        polls += 1;
        assert_eq!(LEFT.get(), Some(policy::rv__turn_budget()));
        if polls == 2 {
            return Poll::Ready(());
        }
        assert_eq!(attempt(cx, |_| Poll::Ready(3)), Poll::Ready(3));
        let old = LEFT.get();
        let failed = std::panic::catch_unwind(|| {
            super::super::serial_driver::drive(async {
                assert_eq!(LEFT.get(), Some(policy::rv__turn_budget()));
                panic!("stop inner poll");
            });
        });
        assert!(failed.is_err());
        assert_eq!(LEFT.get(), old);
        for _ in 1..policy::rv__turn_budget() {
            assert!(attempt(cx, |_| Poll::Ready(())).is_ready());
        }
        attempt(cx, |_| panic!("no allowance"))
    }));
    assert_eq!(polls, 2);
    assert_eq!(LEFT.get(), None);
}

#[test]
fn standalone_workers_can_wait_for_a_deadline_and_yield_without_a_host() {
    super::super::children::drive(async {
        let at = now() + Duration::from_millis(2);
        assert_eq!(workers(), super::super::thread_count());
        let child = super::super::launch_job(Box::pin(async move {
            pause(Duration::ZERO).await;
            sleep_until(at).await;
            pause(Duration::from_millis(1)).await;
            now()
        }));
        assert!(child.await.unwrap() >= at);
    });
}
