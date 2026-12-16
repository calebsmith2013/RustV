// SPDX-License-Identifier: GPL-3.0-only
//! Exercise lifecycle races without sleep-based assertions.
use rustv_modules::task::*;
use std::{
    collections::BTreeMap,
    future::{pending, Future},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::{Barrier, Notify};

async fn bounded(test: impl Future<Output = ()>) {
    tokio::time::timeout(Duration::from_secs(15), test)
        .await
        .expect("pool stalled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn persistent_workers_and_order() {
    bounded(async {
        let pool = rv_pool(4).await.unwrap();
        let mut identities = BTreeMap::new();
        for iteration in 0..100 {
            let barrier = Arc::new(Barrier::new(4));
            let results = rv_scope(pool.clone(), async |scope| {
                for n in 0..4 {
                    let gate = barrier.clone();
                    let pool = pool.clone();
                    rv_fork(scope.clone(), n, move |n| async move {
                        gate.wait().await;
                        Ok((n, rv_worker_index(pool).await.unwrap(), tokio::task::id()))
                    })
                    .await?;
                }
                Ok(())
            })
            .await
            .unwrap();
            let mut current = BTreeMap::new();
            for (i, &(n, worker, id)) in results.as_slice().iter().enumerate() {
                assert_eq!(n, i);
                assert!(current.insert(worker, id).is_none());
            }
            assert_eq!(current.len(), 4);
            if iteration == 0 {
                identities = current;
            } else {
                assert_eq!(identities, current);
            }
        }
        rv_close_pool(pool).await.unwrap();
    })
    .await;
}

struct CountDrop(Arc<AtomicUsize>);
impl Drop for CountDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[tokio::test]
async fn drain_on_failure_and_panic() {
    bounded(async {
        let pool = rv_pool(2).await.unwrap();
        for panic in [false, true] {
            let gate = Arc::new(Barrier::new(2));
            let drops = Arc::new(AtomicUsize::new(0));
            let failed = rv_scope(pool.clone(), async |scope| {
                let a = gate.clone();
                rv_fork(
                    scope.clone(),
                    CountDrop(drops.clone()),
                    move |guard| async move {
                        a.wait().await;
                        pending::<()>().await;
                        drop(guard);
                        Ok(1)
                    },
                )
                .await?;
                let b = gate.clone();
                rv_fork(scope, (), move |_| async move {
                    b.wait().await;
                    if panic {
                        panic!("failed job");
                    }
                    Err("child error".into())
                })
                .await?;
                // A failing child interrupts even an indefinitely blocked body.
                pending().await
            })
            .await;
            assert_eq!(
                failed.err().as_deref(),
                Some(if panic {
                    "task scope child panicked"
                } else {
                    "child error"
                })
            );
            assert_eq!(drops.load(Ordering::SeqCst), 1);
        }
        let okay = rv_scope(pool.clone(), async |scope| {
            rv_fork(scope, 5, |n| async move { Ok(n + 1) }).await
        })
        .await
        .unwrap();
        assert_eq!(okay.as_slice(), &[6]);
        rv_close_pool(pool).await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn dropping_caller_cancels_queued_and_running_work() {
    bounded(async {
        let pool = rv_pool(1).await.unwrap();
        let drops = Arc::new(AtomicUsize::new(0));
        let entered = Arc::new(Notify::new());
        let full = Notify::new();
        let mut caller = Box::pin(rv_scope(pool.clone(), async |scope| {
            let started = entered.clone();
            rv_fork(
                scope.clone(),
                CountDrop(drops.clone()),
                move |guard| async move {
                    started.notify_one();
                    pending::<()>().await;
                    drop(guard);
                    Ok(())
                },
            )
            .await?;
            entered.notified().await;
            rv_fork(
                scope.clone(),
                CountDrop(drops.clone()),
                |guard| async move {
                    drop(guard);
                    panic!("cancelled job was executed");
                },
            )
            .await?;
            full.notify_one();
            rv_fork(scope, (), |_| async { Ok(()) }).await?;
            panic!("unbounded submission");
        }));
        tokio::select! {
            biased;
            _ = &mut caller => panic!("caller finished early"),
            _ = full.notified() => (),
        }
        drop(caller);
        rv_close_pool(pool).await.unwrap();
        assert_eq!(drops.load(Ordering::SeqCst), 2);
    })
    .await;
}

#[tokio::test]
async fn closing_drains_accepted_jobs_and_rejects_waiters() {
    bounded(async {
        let pool = rv_pool(1).await.unwrap();
        let block = Arc::new(Notify::new());
        let full = Notify::new();
        let mut caller = Box::pin(rv_scope(pool.clone(), async |scope| {
            let start = block.clone();
            rv_fork(scope.clone(), 1, move |n| async move {
                start.notified().await;
                Ok(n)
            })
            .await?;
            rv_fork(scope.clone(), 2, |n| async move { Ok(n) }).await?;
            full.notify_one();
            let failed = rv_fork(scope, 3, |n| async move { Ok(n) }).await;
            assert_eq!(failed.err().as_deref(), Some("worker pool is closed"));
            block.notify_one();
            Ok(())
        }));
        tokio::select! {
            _ = &mut caller => panic!("submitted past capacity"),
            _ = full.notified() => (),
        }
        let (values, first, second) =
            tokio::join!(caller, rv_close_pool(pool.clone()), rv_close_pool(pool));
        assert_eq!(values.unwrap().as_slice(), &[1, 2]);
        first.unwrap();
        second.unwrap();
    })
    .await;
}
