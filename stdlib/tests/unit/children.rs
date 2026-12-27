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
    let child = super::Child::<()>::new(Box::pin(async { panic!("abandoned job ran") }));
    drop(super::Reservation(Some(child.clone())));
    let issue = super::drive(std::future::poll_fn(|cx| child.poll_join(cx))).unwrap_err();
    assert_eq!(issue.to_string(), "child worker stopped");
    assert!(child.slot.lock().unwrap().work.is_none());
    child.waker.wake_by_ref();
    child.cancel();
}

#[test]
fn native_cancellation_before_dispatch_cannot_revive_a_job() {
    let marker = Arc::new(());
    let owned = marker.clone();
    let child = super::Child::<()>::new(Box::pin(async move {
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

#[test]
fn jobs_return_non_sync_values_and_preserve_a_ready_result_across_abort() {
    use std::cell::Cell;
    super::drive(async {
        let mut jobs = Vec::new();
        for i in 0..100 {
            jobs.push(super::launch_job(Box::pin(async move {
                crate::rv_sleep(i % 3).await;
                Cell::new(i)
            })));
        }
        for (i, job) in jobs.into_iter().enumerate() {
            assert_eq!(job.await.unwrap().get(), i as u64);
        }

        // Run one job manually to control the interval before its join.
        let child = super::Child::new(Box::pin(async { Cell::new(23u64) }));
        child.slot.lock().unwrap().phase = super::State::v_Ready;
        child.run();
        let task = super::Job(super::Handle::Native(child));
        task.abort_handle().abort();
        task.abort();
        assert_eq!(task.await.unwrap().get(), 23);

        let failed = super::launch_job::<u32>(Box::pin(async { panic!("job failed") }));
        let issue = failed.await.unwrap_err();
        assert!(issue.is_panic());
        assert_eq!(issue.to_string(), "job failed");
    });
}

#[test]
fn abort_joins_a_running_job_only_after_its_payload_is_released() {
    use std::{
        future::Future,
        sync::mpsc,
        task::{Context, Waker},
        time::Duration,
    };

    struct Payload(mpsc::Sender<()>, mpsc::Receiver<()>);
    impl Drop for Payload {
        fn drop(&mut self) {
            self.0.send(()).unwrap();
            self.1.recv_timeout(Duration::from_secs(15)).unwrap();
        }
    }

    let (entered, started) = mpsc::channel();
    let (resume, gate) = mpsc::channel();
    let (dropping, cleaning) = mpsc::channel();
    let (finish, release) = mpsc::channel();
    let limit = Duration::from_secs(15);
    super::drive(async {
        let mut job = Box::pin(super::launch_job(Box::pin(async move {
            entered.send(()).unwrap();
            gate.recv_timeout(limit).unwrap();
            Payload(dropping, release)
        })));
        started.recv_timeout(limit).unwrap();
        let abort = job.abort_handle();
        abort.abort();
        resume.send(()).unwrap();
        cleaning.recv_timeout(limit).unwrap();
        let mut ctx = Context::from_waker(Waker::noop());
        assert!(job.as_mut().poll(&mut ctx).is_pending());
        job.abort();
        assert!(job.as_mut().poll(&mut ctx).is_pending());
        finish.send(()).unwrap();
        assert!(matches!(job.await, Err(super::JobError::Cancelled)));
    });
}

#[test]
fn cancelling_a_suspended_job_reports_a_panicking_destructor_once() {
    struct Broken;
    impl Drop for Broken {
        fn drop(&mut self) { panic!("broken cleanup"); }
    }

    let value = Broken;
    let child = super::Child::new(Box::pin(async move {
        std::future::pending::<()>().await;
        drop(value);
    }));
    child.slot.lock().unwrap().phase = super::State::v_Ready;
    child.run();
    let task = super::Job(super::Handle::Native(child));
    task.abort();
    task.abort();
    assert!(super::drive(task).unwrap_err().is_panic());
}

#[test]
fn diagnostic_numbers_follow_child_polls_and_restore_their_parent() {
    use crate::trace::{child, task_id};
    use std::future::{poll_fn, Future};
    use std::task::{Context, Poll, Waker};

    assert_eq!(task_id(), None);
    let mut outer = Box::pin(child(async {
        let first = task_id().unwrap();
        assert_eq!(task_id(), Some(first));
        let nested = child(async { task_id().unwrap() }).await;
        assert_ne!(nested, first);
        assert_eq!(task_id(), Some(first));
        let mut suspended = false;
        poll_fn(|cx| {
            if suspended {
                return Poll::Ready(());
            }
            suspended = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }).await;
        assert_eq!(task_id(), Some(first));
        first
    }));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(outer.as_mut().poll(&mut cx).is_pending());
    assert_eq!(task_id(), None);
    let mut sibling = std::pin::pin!(child(async { task_id().unwrap() }));
    let Poll::Ready(other) = sibling.as_mut().poll(&mut cx) else { panic!() };
    std::thread::spawn(move || {
        let mut cx = Context::from_waker(Waker::noop());
        let Poll::Ready(first) = outer.as_mut().poll(&mut cx) else { panic!() };
        assert_ne!(first, other);
        assert_eq!(task_id(), None);
    })
    .join()
    .unwrap();
    assert_eq!(task_id(), None);
}

#[test]
fn a_service_releases_its_result_after_the_last_listener_leaves() {
    use std::{future::poll_fn, sync::mpsc, task::Poll, time::Duration};

    struct Flushed(mpsc::Sender<()>);
    impl Drop for Flushed {
        fn drop(&mut self) {
            self.0.send(()).unwrap();
        }
    }
    let (park, parked) = mpsc::channel();
    let (finish, flushed) = mpsc::channel();
    super::drive(async {
        let job = super::launch_service(Box::pin(async move {
            let mut park = Some(park);
            poll_fn(|cx| match park.take() {
                Some(tx) => {
                    tx.send(cx.waker().clone()).unwrap();
                    Poll::Pending
                }
                None => Poll::Ready(()),
            })
            .await;
            Flushed(finish)
        }));
        let stop = parked.recv_timeout(Duration::from_secs(10)).unwrap();
        drop(job);
        // This is the only wake after dropping the listener. A stale
        // copy of the signal must not keep the completed result alive.
        stop.wake_by_ref();
        flushed.recv_timeout(Duration::from_secs(10)).unwrap();
        stop.wake();
    });
}

#[test]
fn native_callback_borrows_main_thread_state_and_restores_its_caller() {
    use std::{cell::Cell, rc::Rc, thread};

    crate::block_on(async {
        let outer = super::active();
        let owner = thread::current().id();
        let local = Rc::new(Cell::new(0));
        for i in 1..=4 {
            let result = crate::block_on_native(async {
                assert!(super::active());
                let worker = crate::worker(|| thread::current().id()).await;
                assert_ne!(worker, owner);
                crate::rv_sleep(1).await;
                assert_eq!(thread::current().id(), owner);
                local.set(local.get() + 1);
                &local
            });
            assert!(Rc::ptr_eq(result, &local));
            assert_eq!(result.get(), i);
            assert_eq!(super::active(), outer);
        }
        #[cfg(panic = "unwind")]
        {
            let failed = std::panic::catch_unwind(|| {
                crate::block_on_native(async { panic!("aborted callback") })
            });
            assert!(failed.is_err());
            assert_eq!(super::active(), outer);
        }
    });
}
