// SPDX-License-Identifier: GPL-3.0-only
use super::{join_tasks, schedule};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
#[cfg(feature = "shared-runtime")]
use tokio::runtime::Builder;

// Use one runtime thread so all five children are still unpolled when the
// parent first suspends. No timer or thread timing determines the result.
#[test]
#[cfg(feature = "shared-runtime")]
fn abandoning_join_aborts_the_current_child_and_unvisited_tail() {
    struct Probe(Arc<AtomicUsize>);
    impl Drop for Probe {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let released = Arc::new(AtomicUsize::new(0));
            let mut tasks = Vec::new();
            for _ in 0..5 {
                let probe = Probe(released.clone());
                tasks.push(schedule(Box::pin(async move {
                    let _probe = probe;
                    std::future::pending::<()>().await;
                })));
            }
            let mut joining = Box::pin(join_tasks(tasks));
            std::future::poll_fn(|cx| {
                use std::future::Future;
                assert!(joining.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            })
            .await;
            drop(joining);
            for _ in 0..10 {
                tokio::task::yield_now().await;
                if released.load(Ordering::SeqCst) == 5 {
                    break;
                }
            }
            assert_eq!(released.load(Ordering::SeqCst), 5);
        });
}

#[test]
#[cfg(feature = "shared-runtime")]
fn a_failure_still_joins_later_children() {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let count = Arc::new(AtomicUsize::new(0));
            let completed = count.clone();
            let first = schedule(Box::pin(async {
                panic!("first child");
            }));
            let last = schedule(Box::pin(async move {
                tokio::task::yield_now().await;
                completed.store(1, Ordering::SeqCst);
            }));
            let error = tokio::spawn(join_tasks(vec![first, last]))
                .await
                .unwrap_err();
            assert!(error.is_panic());
            let message = error.into_panic().downcast::<String>().unwrap();
            assert!(message.starts_with("child task failed: "), "{message}");
            assert!(message.contains("first child"), "{message}");
            assert_eq!(count.load(Ordering::SeqCst), 1);
        });
}

#[test]
fn native_schedules_keep_one_active_poll_and_coalesce_early_wakes() {
    use std::{task::Poll, time::Duration};

    assert!(!super::active());
    let total = Arc::new(AtomicUsize::new(0));
    super::drive(async {
        assert!(super::active());
        #[cfg(feature = "shared-runtime")]
        assert!(tokio::runtime::Handle::try_current().is_err());
        let mut children = Vec::new();
        for _ in 0..48 {
            let count = total.clone();
            children.push(schedule(Box::pin(async move {
                assert!(super::active());
                #[cfg(feature = "shared-runtime")]
                assert!(tokio::runtime::Handle::try_current().is_err());
                let mut index = 0;
                let exclusive = AtomicUsize::new(0);
                std::future::poll_fn(|cx| {
                    assert_eq!(exclusive.fetch_add(1, Ordering::SeqCst), 0);
                    let done = index == 63;
                    if !done {
                        cx.waker().wake_by_ref();
                        cx.waker().clone().wake();
                        std::thread::yield_now();
                    }
                    index += 1;
                    count.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(exclusive.fetch_sub(1, Ordering::SeqCst), 1);
                    if done {
                        Poll::Ready(())
                    } else {
                        Poll::Pending
                    }
                })
                .await;
                let expected = std::thread::current().id();
                let work = crate::worker(|| {
                    #[cfg(feature = "shared-runtime")]
                    assert!(tokio::runtime::Handle::try_current().is_err());
                    std::thread::sleep(Duration::from_millis(1));
                    std::thread::current().id()
                })
                .await;
                assert_ne!(expected, work);
                crate::rv_sleep(1).await;
            })));
        }
        join_tasks(children).await;
    });
    assert_eq!(total.load(Ordering::SeqCst), 48 * 64);
    assert!(!super::active());
}

#[test]
fn native_drop_during_a_poll_disarms_a_waiting_child_and_all_late_wakes() {
    use std::{sync::mpsc, task::Poll, time::Duration};

    struct Hold(mpsc::Sender<()>);
    impl Drop for Hold {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    let (entered, ready) = mpsc::channel();
    let (go, gate) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let turns = Arc::new(AtomicUsize::new(0));
    let count = turns.clone();
    let limit = Duration::from_secs(15);
    super::drive(async {
        let child = schedule(Box::pin(async move {
            let _held = Hold(release);
            std::future::poll_fn(move |cx| {
                assert_eq!(count.fetch_add(1, Ordering::SeqCst), 0);
                entered.send(cx.waker().clone()).unwrap();
                gate.recv_timeout(limit).unwrap();
                Poll::<()>::Pending
            })
            .await;
        }));
        let waker = ready.recv_timeout(limit).unwrap();
        waker.wake_by_ref();
        drop(child);
        assert!(released.try_recv().is_err());
        waker.wake_by_ref();
        go.send(()).unwrap();
        released.recv_timeout(limit).unwrap();
        waker.wake();
    });
    assert_eq!(turns.load(Ordering::SeqCst), 1);
}

#[test]
fn abandoned_dispatch_releases_captures_without_polling_and_reports_failure() {
    let child = super::Child::new(Box::pin(async { panic!("abandoned job ran") }));
    drop(super::Reservation(Some(child.clone())));
    let issue = super::drive(child.join()).unwrap_err();
    assert_eq!(issue, "child worker stopped");
    assert!(child.slot.lock().unwrap().work.is_none());
    child.waker.wake_by_ref();
    child.cancel();
}

#[test]
fn native_cancellation_before_dispatch_cannot_revive_a_job() {
    let marker = Arc::new(());
    let owned = marker.clone();
    let child = super::Child::new(Box::pin(async move {
        drop(owned);
        panic!("cancelled job ran");
    }));
    child.cancel();
    child.run();
    child.waker.wake_by_ref();
    assert_eq!(Arc::strong_count(&marker), 1);
    assert!(child.slot.lock().unwrap().phase == super::State::v_Done);
}

#[test]
#[cfg(panic = "unwind")]
fn native_parent_drains_siblings_and_restores_the_calling_thread_after_panics() {
    let observed = Arc::new(AtomicUsize::new(0));
    let count = observed.clone();
    let error = std::panic::catch_unwind(|| {
        super::drive(async move {
            let bad = schedule(Box::pin(async {
                panic!("first failed");
            }));
            let child = schedule(Box::pin(async move {
                let nested = schedule(Box::pin(async move {
                    crate::rv_sleep(2).await;
                    count.fetch_add(1, Ordering::SeqCst);
                }));
                join_tasks(vec![nested]).await;
                panic!("last failed");
            }));
            join_tasks(vec![bad, child]).await;
        })
    })
    .unwrap_err();
    assert_eq!(observed.load(Ordering::SeqCst), 1);
    let message = error.downcast_ref::<String>().unwrap();
    assert_eq!(message, "child task failed: last failed");
    assert!(!super::active());
    super::drive(async {
        join_tasks(vec![schedule(Box::pin(async {}))]).await;
    });
}
