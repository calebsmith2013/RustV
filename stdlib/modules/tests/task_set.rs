// SPDX-License-Identifier: GPL-3.0-only
use super::task_set::Jobs;
use std::{
    future::{pending, Future},
    sync::{atomic::{AtomicUsize, Ordering}, Arc},
    task::{Context, Wake, Waker},
    time::Duration,
};

fn run(job: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap()
        .block_on(async { tokio::time::timeout(Duration::from_secs(30), job).await.unwrap() });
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
        let gate = Arc::new(tokio::sync::Notify::new());
        let ready = gate.clone();
        jobs.spawn(async move { ready.notified().await; 17 });
        let signal = Arc::new(Signal::default());
        {
            let waker = Waker::from(signal.clone());
            let mut wait = Box::pin(jobs.join_next());
            assert!(wait.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
        }
        assert_eq!(Arc::strong_count(&signal), 1);
        gate.notify_one();
        assert_eq!(jobs.join_next().await.unwrap().unwrap(), 17);
        assert_eq!(signal.0.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn ready_order_is_independent_of_submission_and_survives_failure() {
    run(async {
        let mut jobs = Jobs::new();
        let gates: Vec<_> = (0..4).map(|_| Arc::new(tokio::sync::Notify::new())).collect();
        let finished = Arc::new(tokio::sync::Notify::new());
        for (id, gate) in gates.iter().cloned().enumerate() {
            let done = finished.clone();
            jobs.spawn(async move {
                gate.notified().await;
                // The single-thread scheduler cannot resume the observer
                // until this task returns or unwinds.
                done.notify_one();
                if id == 1 { panic!("worker failure"); }
                id
            });
        }
        assert!(jobs.try_join_next().is_none());
        for id in [3, 1, 2, 0] {
            gates[id].notify_one();
            finished.notified().await;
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
            tokio::task::yield_now().await;
            jobs.shutdown().await;
            assert_eq!(jobs.len(), 0);
        }
        assert_eq!(count.load(Ordering::SeqCst), 32);
        let held = DropCount(count.clone());
        jobs.spawn(async move { pending::<()>().await; drop(held); });
        tokio::task::yield_now().await;
        drop(jobs);
        while count.load(Ordering::SeqCst) != 33 { tokio::task::yield_now().await; }
    });
}

#[test]
fn concurrent_notifications_are_collected_once() {
    tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_time()
        .build().unwrap().block_on(async {
        tokio::time::timeout(Duration::from_secs(45), async {
            let mut set = Jobs::new();
            let mut seen = vec![false; 4096];
            for i in 0..seen.len() {
                set.spawn(async move {
                    for _ in 0..i%4 { tokio::task::yield_now().await; }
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
