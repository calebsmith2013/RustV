// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::{
    process::ExitCode,
    sync::{mpsc, Weak},
};

struct Probe(Weak<TaskSet<u64>>, mpsc::Sender<bool>);

impl Drop for Probe {
    fn drop(&mut self) {
        let group = self.0.upgrade().unwrap();
        let unlocked = group.tasks.try_lock().is_ok();
        self.1.send(unlocked).unwrap();
    }
}

#[test]
fn standalone_abort_releases_outside_the_group_and_leaves_later_work_joinable() {
    let status = rustv_std::prelude::parallel::run_app(Box::pin(async {
        let group = rv_group::<u64>().await;
        let (dropped, ready) = mpsc::channel();
        let (entered, start) = mpsc::channel();
        let limit = Duration::from_secs(30);
        let probe = Probe(Arc::downgrade(&group), dropped);
        rv_submit(group.clone(), probe, move |held| async move {
            entered.send(()).unwrap();
            std::future::pending::<()>().await;
            drop(held);
            0
        })
        .await;
        start.recv_timeout(limit).unwrap();
        rv_cancel_group(group.clone()).await;
        assert!(ready.recv_timeout(limit).unwrap());
        assert_eq!(rv_pending(group.clone()).await, 1);
        rv_submit(group.clone(), 21, |n| async move { n * 2 }).await;
        assert_eq!(rv_next(group.clone()).await.unwrap(), Some(42));
        assert_eq!(rv_next(group.clone()).await.unwrap(), None);
        assert_eq!(rv_pending(group.clone()).await, 0);
        ExitCode::SUCCESS
    }));
    assert_eq!(status, ExitCode::SUCCESS);
}

#[test]
fn standalone_completions_are_delivered_once_across_repeated_wakes_and_aborts() {
    let status = rustv_std::prelude::parallel::run_app(Box::pin(async {
        let mut jobs = Jobs::new();
        for _ in 0..32 {
            jobs.spawn(std::future::pending::<usize>());
        }
        let retiring = jobs.abort_handles();
        for value in 0..2048 {
            jobs.spawn(async move {
                let mut initial = true;
                std::future::poll_fn(|cx| {
                    if std::mem::take(&mut initial) {
                        for _ in 0..4 {
                            cx.waker().wake_by_ref();
                        }
                        std::task::Poll::Pending
                    } else {
                        std::task::Poll::Ready(value)
                    }
                })
                .await
            });
        }
        jobs.spawn(async { panic!("task set failure") });
        for handle in retiring {
            handle.abort();
        }
        let mut seen = vec![false; 2048];
        let mut cancelled = 0;
        let mut failed = 0;
        while let Some(value) = jobs.join_next().await {
            match value {
                Ok(index) => assert!(!std::mem::replace(&mut seen[index], true)),
                Err(error) if error.is_cancelled() => cancelled += 1,
                Err(error) => {
                    assert!(error.is_panic());
                    assert_eq!(error.to_string(), "task set failure");
                    failed += 1;
                }
            }
        }
        assert!(seen.into_iter().all(|done| done));
        assert_eq!((cancelled, failed, jobs.len()), (32, 1, 0));
        ExitCode::SUCCESS
    }));
    assert_eq!(status, ExitCode::SUCCESS);
}
