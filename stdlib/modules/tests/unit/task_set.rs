// SPDX-License-Identifier: GPL-3.0-only
use super::{task_buffer::channel, task_set::Jobs};
use std::{
    future::{pending, Future},
    sync::{atomic::{AtomicUsize, Ordering}, Arc},
    task::{Context, Wake, Waker},
    time::Duration,
};

// A series of submissions, acknowledgements and aborts must share a
// single poller until the parent yields to the paused queue.
fn run(job: impl Future<Output = ()> + 'static) {
    crate::task_clock_tests::run(async move {
        crate::task_clock::timeout(Duration::from_secs(30), job).await.unwrap();
    });
}

struct DropCount(Arc<AtomicUsize>);
impl Drop for DropCount {
    fn drop(&mut self) { self.0.fetch_add(1, Ordering::SeqCst); }
}

#[derive(Default)]
struct Signal(AtomicUsize);
impl Wake for Signal {
    fn wake(self: Arc<Self>) { self.0.fetch_add(1, Ordering::SeqCst); }
}

#[test]
fn cancellation_before_first_poll_still_reports_every_job() {
    run(async {
        let count = Arc::new(AtomicUsize::new(0));
        let mut jobs: Jobs<u64> = Jobs::new();
        for _ in 0..23 {
            let held = DropCount(count.clone());
            jobs.spawn(async move { drop(held); panic!("aborted job ran"); });
        }
        jobs.abort_all();
        jobs.abort_all();
        assert_eq!(jobs.len(), 23);
        for _ in 0..23 {
            assert!(jobs.join_next().await.unwrap().unwrap_err().is_cancelled());
        }
        assert_eq!(count.load(Ordering::SeqCst), 23);
        assert!(jobs.join_next().await.is_none());
        jobs.spawn(async { 42 });
        assert_eq!(jobs.join_next().await.unwrap().unwrap(), 42);
    });
}

#[test]
fn interrupted_wait_does_not_retain_the_waiter_or_consume_a_job() {
    run(async {
        let mut jobs = Jobs::new();
        let (gate, mut ready) = channel(1);
        jobs.spawn(async move { ready.recv().await.unwrap(); 17 });
        let signal = Arc::new(Signal::default());
        {
            let waker = Waker::from(signal.clone());
            let mut wait = Box::pin(jobs.join_next());
            assert!(wait.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
        }
        assert_eq!(Arc::strong_count(&signal), 1);
        gate.try_send(()).unwrap();
        assert_eq!(jobs.join_next().await.unwrap().unwrap(), 17);
        assert_eq!(signal.0.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn ready_order_is_independent_of_submission_and_survives_failure() {
    run(async {
        let mut jobs = Jobs::new();
        let mut gates = Vec::new();
        let (notify, mut finished) = channel(1);
        for id in 0..4 {
            let (start, mut gate) = channel(1);
            gates.push(start);
            let done = notify.clone();
            jobs.spawn(async move {
                gate.recv().await.unwrap();
                // The single-thread scheduler cannot resume the observer
                // until this task returns or unwinds.
                done.try_send(()).unwrap();
                if id == 1 { panic!("worker failure"); }
                id
            });
        }
        assert!(jobs.try_join_next().is_none());
        for id in [3, 1, 2, 0] {
            gates[id].try_send(()).unwrap();
            finished.recv().await.unwrap();
        }
        assert_eq!(jobs.try_join_next().unwrap().unwrap(), 3);
        assert!(jobs.join_next().await.unwrap().unwrap_err().is_panic());
        assert_eq!(jobs.join_next().await.unwrap().unwrap(), 2);
        assert_eq!(jobs.join_next().await.unwrap().unwrap(), 0);
        assert!(jobs.try_join_next().is_none());
        assert_eq!(jobs.len(), 0);
    });
}

#[test]
fn shutting_down_and_dropping_never_detach_work() {
    run(async {
        let mut jobs = Jobs::new();
        let count = Arc::new(AtomicUsize::new(0));
        for _ in 0..2 {
            for _ in 0..16 {
                let held = DropCount(count.clone());
                jobs.spawn(async move { pending::<()>().await; drop(held); });
            }
            rustv_std::rv_sleep(0).await;
            jobs.shutdown().await;
            assert_eq!(jobs.len(), 0);
        }
        assert_eq!(count.load(Ordering::SeqCst), 32);
        let held = DropCount(count.clone());
        jobs.spawn(async move { pending::<()>().await; drop(held); });
        rustv_std::rv_sleep(0).await;
        drop(jobs);
        rustv_std::rv_sleep(0).await;
        assert_eq!(count.load(Ordering::SeqCst), 33);
    });
}

#[test]
fn concurrent_notifications_are_collected_once() {
    rustv_std::block_on_native(async {
        crate::task_clock::timeout(Duration::from_secs(45), async {
            let mut set = Jobs::new();
            let mut seen = vec![false; 4096];
            for i in 0..seen.len() {
                set.spawn(async move {
                    for _ in 0..i%4 { rustv_std::rv_sleep(0).await; }
                    i
                });
            }
            let mut left = seen.len();
            while let Some(done) = set.join_next().await {
                assert!(!std::mem::replace(&mut seen[done.unwrap()], true));
                left -= 1;
                assert_eq!(set.len(), left);
            }
            assert!(seen.into_iter().all(|v| v));
        }).await.unwrap();
    });
}
