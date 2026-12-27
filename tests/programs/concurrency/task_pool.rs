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

mod poll_pair;

fn run(job: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(job);
}

fn run_parallel(job: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap()
        .block_on(job);
}

async fn reach_capacity(mut caller: std::pin::Pin<&mut impl Future>, full: &Notify) {
    let mut signal = std::pin::pin!(full.notified());
    std::future::poll_fn(|cx| {
        assert!(caller.as_mut().poll(cx).is_pending(), "submitted past capacity");
        signal.as_mut().poll(cx)
    }).await;
}

#[test]
fn cancelled_wait_never_polls_a_ready_non_send_payload() {
    run(async {
        let token = rv_cancellation().await;
        let flag = std::rc::Rc::new(std::cell::Cell::new(false));
        let job = async {
            flag.set(true);
            std::rc::Rc::clone(&flag)
        };
        assert!(rv_cancel(token.clone()).await);
        assert!(until(&token, job).await.is_none());
        assert!(!flag.get());
        let live = rv_cancellation().await;
        let result = until(&live, async { std::rc::Rc::clone(&flag) }).await.unwrap();
        assert!(std::rc::Rc::ptr_eq(&flag, &result));
    });
}

#[test]
fn process_capacity() {
    crate::run(async {
        assert_eq!(
            rv_cpu_count().await,
            std::thread::available_parallelism().map_or(1, |count| count.get() as u64),
        );
    });
}

mod policy {
    #![allow(unused_braces, unused_parens, nonstandard_style, dead_code)]
    mod host {
        pub(super) async fn rv_available_cpus() -> Option<u64> {
            None
        }
    }
    use rustv_std::prelude::*;
    include!("../../../build/task.rs");

    #[test]
    fn unavailable_and_oversized_requests() {
        crate::run(async {
            assert_eq!(rv_cpu_count().await, 1);
            for available in [0, 1, 2, 12, 16, 17, u64::MAX] {
                for requested in [0, 1, 7, 16, 17, u64::MAX] {
                    let capacity = available.clamp(1, 16);
                    let expected = if requested == 0 {
                        capacity
                    } else {
                        capacity.min(requested)
                    };
                    assert_eq!(rv__worker_limit(requested, available, 16).await, expected);
                }
            }
            assert_eq!(rv__worker_limit(2, 8, 0).await, 1);
        });
    }
}

async fn bounded(test: impl Future<Output = ()>) {
    tokio::time::timeout(Duration::from_secs(15), test)
        .await
        .expect("pool stalled");
}

#[test]
fn persistent_workers_and_order() {
    crate::run_parallel(async {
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
    });
}

struct CountDrop(Arc<AtomicUsize>);
impl Drop for CountDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn drain_on_failure_and_panic() {
    crate::run(async {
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
    });
}

#[test]
fn dropping_caller_cancels_queued_and_running_work() {
    crate::run(async {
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
            reach_capacity(caller.as_mut(), &full).await;
            drop(caller);
            rv_close_pool(pool).await.unwrap();
            assert_eq!(drops.load(Ordering::SeqCst), 2);
        })
        .await;
    });
}

#[test]
fn closing_drains_accepted_jobs_and_rejects_waiters() {
    crate::run(async {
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
            reach_capacity(caller.as_mut(), &full).await;
            let closes = poll_pair::both(rv_close_pool(pool.clone()), rv_close_pool(pool));
            let (values, (first, second)) = poll_pair::both(caller, closes).await;
            assert_eq!(values.unwrap().as_slice(), &[1, 2]);
            first.unwrap();
            second.unwrap();
        })
        .await;
    });
}

// A native payload can call back into the cache during Drop. Allow a
// helper to observe the cache before each destructor returns. A timeout
// bounds the failure if a regression drops the old value under the lock.
#[test]
fn cache_payload_cleanup_can_reenter() {
    crate::run(async {
        struct Probe(Cache<Probe>, Arc<AtomicUsize>);
        impl Drop for Probe {
            fn drop(&mut self) {
                let cache = self.0.clone();
                let runtime = tokio::runtime::Handle::current();
                let (finished, done) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let keys = runtime.block_on(rv_cache_keys(cache));
                    let _ = finished.send(keys);
                });
                if done.recv_timeout(Duration::from_secs(5)).is_ok() {
                    self.1.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        let ready = Arc::new(AtomicUsize::new(0));
        let cache = rv_cache(1).await;
        for key in ["a", "a", "b"] {
            rv_cache_put(
                cache.clone(),
                key.into(),
                Probe(cache.clone(), ready.clone()),
            )
            .await;
        }
        rv_cache_remove(cache.clone(), "b".into()).await;
        rv_cache_put(
            cache.clone(),
            "c".into(),
            Probe(cache.clone(), ready.clone()),
        )
        .await;
        rv_cache_clear(cache).await;
        let disabled = rv_cache(0).await;
        rv_cache_put(
            disabled.clone(),
            "off".into(),
            Probe(disabled.clone(), ready.clone()),
        )
        .await;
        assert!(rv_cache_keys(disabled).await.as_slice().is_empty());
        assert_eq!(ready.load(Ordering::Relaxed), 5);
    });
}

#[test]
fn saturating_retry_steps() {
    assert!(retry_start(0, 1, 1).is_err());
    assert_eq!(retry_start(4, u64::MAX, 10), Ok(10));
    assert_eq!(retry_next(4, 1, 0, 10), Some((2, 0)));
    assert_eq!(retry_next(4, 2, 4, 10), Some((3, 8)));
    assert_eq!(retry_next(4, 3, 8, 10), Some((4, 10)));
    let max = u64::MAX;
    assert_eq!(retry_next(max, max - 1, max / 2 + 1, max), Some((max, max)));
    assert_eq!(retry_next(max, max, max, max), None);
}

#[test]
fn gather_moves_non_clone_results_and_drains_errors() {
    crate::run(async {
        struct Ticket(u64);
        let first = rv_group().await;
        rv_submit(first.clone(), 7, |n| async move { Ticket(n) }).await;
        let ready = tokio::spawn(rv_gather(first)).await.unwrap().unwrap();
        assert_eq!(ready.as_slice()[0].0, 7);

        let second = rv_group::<Result<Ticket, String>>().await;
        rv_submit(second.clone(), (), |()| pending()).await;
        rv_submit(second.clone(), (), |()| async {
            Err("first failure".into())
        })
        .await;
        let outcome = tokio::time::timeout(
            Duration::from_secs(5),
            tokio::spawn(rv_try_gather(second.clone())),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(matches!(outcome, Err(e) if e == "first failure"));
        assert_eq!(rv_pending(second.clone()).await, 0);
        rv_submit(second.clone(), 9, |n| async move { Ok(Ticket(n)) }).await;
        assert_eq!(rv_try_gather(second).await.unwrap().as_slice()[0].0, 9);
    });
}

#[test]
fn deep_cancellation_registers_and_drops_direct_waits() {
    crate::run(async {
        bounded(async {
            let root = rv_cancellation().await;
            let middle = rv_child(root.clone()).await;
            let sibling = rv_child(root.clone()).await;
            let mut leaf = middle.clone();
            for _ in 0..4096 {
                leaf = rv_child(leaf).await;
            }
            for _ in 0..4 {
                let mut pending = std::pin::pin!(rv_wait_cancelled(leaf.clone()));
                std::future::poll_fn(|cx| {
                    assert!(pending.as_mut().poll(cx).is_pending());
                    std::task::Poll::Ready(())
                })
                .await;
            }
            let mut registered = std::pin::pin!(rv_wait_cancelled(leaf.clone()));
            std::future::poll_fn(|cx| {
                assert!(registered.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            })
            .await;
            assert!(rv_cancel(middle).await);
            registered.await;
            assert!(rv_is_cancelled(leaf.clone()).await);
            rv_wait_cancelled(leaf).await;
            assert!(!rv_is_cancelled(sibling.clone()).await);
            assert!(rv_cancel(root).await);
            rv_wait_cancelled(sibling).await;
        })
        .await;
    });
}

#[test]
fn a_panicking_body_releases_the_pool_after_suspending() {
    crate::run(async {
        bounded(async {
            let pool = rv_pool(1).await.unwrap();
            let failed: Result<rustv_std::RvList<u64>, _> = rv_scope(pool.clone(), async |scope| {
                rv_fork(scope, 1, |_| async { pending().await }).await?;
                tokio::task::yield_now().await;
                panic!("failed body")
            })
            .await;
            assert_eq!(failed.err().as_deref(), Some("task scope body panicked"));
            let mut observed = 0;
            let result = rv_scope(pool.clone(), async |scope| {
                observed += 1;
                rv_fork(scope, observed, |n| async move { Ok(n) }).await
            })
            .await
            .unwrap();
            assert_eq!(result.as_slice(), &[1]);
            assert_eq!(observed, 1);
            rv_close_pool(pool).await.unwrap();
        })
        .await;
    });
}

#[test]
fn selecting_closed_and_duplicate_queues_preserves_other_values() {
    crate::run(async {
        use rustv_std::RvList;
        bounded(async {
            let closed = rv_channel_of::<u64>(1).await.unwrap();
            drop(closed.p_sender);
            let a = rv_channel_of(2).await.unwrap();
            let b = rv_channel_of(2).await.unwrap();
            let inputs = RvList::from_vec(vec![
                closed.p_receiver,
                a.p_receiver.clone(),
                b.p_receiver.clone(),
                a.p_receiver.clone(),
            ]);
            assert!(rv_select(RvList::<Receiver<u64>>::from_vec(vec![]))
                .await
                .is_none());
            for _ in 0..4 {
                let mut selection = std::pin::pin!(rv_select(inputs.clone()));
                std::future::poll_fn(|cx| {
                    assert!(selection.as_mut().poll(cx).is_pending());
                    std::task::Poll::Ready(())
                })
                .await;
            }
            rv_send(a.p_sender, 11).await.unwrap();
            rv_send(b.p_sender, 42).await.unwrap();
            let one = rv_select(inputs.clone()).await.unwrap();
            let two = rv_select(inputs.clone()).await.unwrap();
            assert_ne!(one.p_value, two.p_value);
            for hit in [one, two] {
                assert!(matches!((hit.p_index, hit.p_value), (1 | 3, 11) | (2, 42)));
            }
            assert!(rv_select(inputs).await.is_none());
        })
        .await;
    });
}

// Fail on the first suspension, even if the runtime could drive a
// zero-duration timer to completion on its next turn.
async fn first_poll<T>(job: impl Future<Output = T>) -> T {
    let mut job = std::pin::pin!(job);
    std::future::poll_fn(|cx| match job.as_mut().poll(cx) {
        std::task::Poll::Ready(value) => std::task::Poll::Ready(value),
        std::task::Poll::Pending => panic!("zero timeout suspended"),
    })
    .await
}

#[test]
fn immediate_timeout_and_cancelled_send() {
    crate::run(async {
        let polls = std::cell::Cell::new(0);
        let job = rv_timeout((), 0, async |_| {
            std::future::poll_fn(|_| {
                polls.set(polls.get() + 1);
                std::task::Poll::<()>::Pending
            })
            .await
        });
        assert_eq!(first_poll(job).await, None);
        assert_eq!(polls.get(), 1);
        assert_eq!(first_poll(rv_timeout(5, 0, async |n| n + 1)).await, Some(6));

        let token = rv_cancellation().await;
        assert!(!first_poll(rv_wait_cancelled_timeout(token.clone(), 0)).await);
        let queue = rv_channel_of(1).await.unwrap();
        assert!(rv_cancel(token.clone()).await);
        assert!(first_poll(rv_wait_cancelled_timeout(token.clone(), 0)).await);
        assert_eq!(rv_send_until(queue.p_sender.clone(), 10, token).await, Ok(false));
        assert_eq!(rv_try_send(queue.p_sender.clone(), 11).await, Ok(true));
        assert_eq!(rv_receive(queue.p_receiver).await, Some(11));
        assert_eq!(
            rv_send_until(queue.p_sender, 12, rv_cancellation().await).await,
            Err("channel closed".to_owned())
        );
    });
}

#[test]
fn zero_polls_and_cancelled_reads_preserve_queue_contents() {
    crate::run(async {
        use rustv_std::RvList;
        struct Message(u64);
        let queue = rv_channel_of::<Message>(2).await.unwrap();
        let receiver = queue.p_receiver;
        let inputs = RvList::from_vec(vec![receiver.clone(), receiver.clone()]);
        assert!(first_poll(rv_receive_timeout(receiver.clone(), 0)).await.is_none());
        assert!(first_poll(rv_select_timeout(inputs.clone(), 0)).await.is_none());

        let token = rv_cancellation().await;
        rv_cancel(token.clone()).await;
        rv_send(queue.p_sender.clone(), Message(17)).await.unwrap();
        rv_send(queue.p_sender, Message(23)).await.unwrap();
        assert!(rv_receive_until(receiver.clone(), token.clone()).await.is_none());
        assert!(rv_select_until(inputs.clone(), token).await.is_none());
        let selected = first_poll(rv_select_timeout(inputs.clone(), 0)).await.unwrap();
        assert!(selected.p_index <= 1);
        assert_eq!(selected.p_value.0, 17);
        let next = first_poll(rv_receive_timeout(receiver.clone(), 0)).await.unwrap();
        assert_eq!(next.0, 23);
        assert!(first_poll(rv_select_timeout(inputs, 0)).await.is_none());
        assert!(rv_receive_until(receiver, rv_cancellation().await).await.is_none());
    });
}

#[test]
fn immediate_reads_of_ready_queues_do_not_need_a_timer_tick() {
    crate::run(async {
        let queue = rv_channel_of(1).await.unwrap();
        let inputs = rustv_std::RvList::from_vec(vec![queue.p_receiver.clone()]);
        for index in 0..512 {
            assert!(rv_try_send(queue.p_sender.clone(), index).await.unwrap());
            let item = if index % 2 == 0 {
                first_poll(rv_receive_timeout(queue.p_receiver.clone(), 0)).await
            } else {
                first_poll(rv_select_timeout(inputs.clone(), 0)).await.map(|hit| hit.p_value)
            };
            assert_eq!(item, Some(index));
        }
    });
}

#[test]
fn interrupted_join_keeps_the_job_and_distinguishes_an_empty_group() {
    crate::run(async {
        struct Message(u64);
        let group = rv_group::<Message>().await;
        let empty = first_poll(rv_next_timeout(group.clone(), 0)).await.unwrap();
        assert!(matches!(empty, Some(None)));
        let gate = Arc::new(Notify::new());
        rv_submit(group.clone(), gate.clone(), |ready| async move {
            ready.notified().await;
            Message(42)
        })
        .await;
        let pending = first_poll(rv_next_timeout(group.clone(), 0)).await.unwrap();
        assert!(pending.is_none());
        let token = rv_cancellation().await;
        rv_cancel(token.clone()).await;
        gate.notify_one();
        assert!(rv_next_until(group.clone(), token).await.unwrap().is_none());
        assert_eq!(rv_pending(group.clone()).await, 1);
        let done = rv_next_until(group.clone(), rv_cancellation().await).await.unwrap();
        assert_eq!(done.unwrap().unwrap().0, 42);
        assert_eq!(rv_pending(group).await, 0);
    });
}

#[test]
fn repeated_empty_group_polls_stay_distinct_from_a_timeout() {
    crate::run(async {
        let empty = rv_group::<u64>().await;
        for _ in 0..512 {
            assert_eq!(first_poll(rv_next_timeout(empty.clone(), 0)).await, Ok(Some(None)));
        }
    });
}

#[test]
fn slot_storage_accepts_payloads_without_clone() {
    crate::run(async {
        struct Owned(u64);
        let store = Slot::<Owned>::default();
        let snapshot = ReadSlot {
            p_revision: 0,
            p_value: Some(Owned(41)),
        };
        let original = snapshot.p_value.unwrap();
        assert_eq!(original.0, 41);
        assert!(rv_slot_publish(store.clone(), snapshot.p_revision, original).await);
        assert!(!rv_slot_publish(store, 0, Owned(42)).await);

        let shared = rv_slot::<String>().await;
        let initial = rv_slot_read(shared.clone()).await;
        assert_eq!((initial.p_revision, initial.p_value), (0, None));
        assert!(rv_slot_publish(shared.clone(), 0, "first".into()).await);
        let first = rv_slot_read(shared.clone()).await;
        assert!(rv_slot_publish(shared, 1, "next".into()).await);
        assert_eq!((first.p_revision, first.p_value.as_deref()), (1, Some("first")));
    });
}

#[test]
fn group_reuse_keeps_results_and_accounts_for_every_removal() {
    crate::run(async {
        struct Message(u64);
        let group = rv_group::<Message>().await;
        let done = Arc::new(Notify::new());
        rv_cancel_group(group.clone()).await;
        rv_submit(group.clone(), done.clone(), |finished| async move {
            finished.notify_one();
            Message(11)
        }).await;
        // The single-threaded executor finishes the poll before resuming us.
        done.notified().await;
        rv_submit(group.clone(), (), |_| pending()).await;
        rv_cancel_group(group.clone()).await;
        rv_cancel_group(group.clone()).await;
        assert_eq!(rv_pending(group.clone()).await, 2);
        rv_submit(group.clone(), (), |_| pending()).await;
        rv_cancel_group(group.clone()).await;
        assert_eq!(rv_pending(group.clone()).await, 3);
        let results = tokio::time::timeout(Duration::from_secs(5), rv_gather(group.clone()))
            .await.unwrap().unwrap();
        assert_eq!(results.as_slice().len(), 1);
        assert_eq!(results.as_slice()[0].0, 11);
        assert_eq!(rv_pending(group.clone()).await, 0);

        rv_submit(group.clone(), (), |_| async { panic!("job error") }).await;
        assert!(rv_next(group.clone()).await.is_err());
        assert_eq!(rv_pending(group.clone()).await, 0);
        rv_submit(group.clone(), 23, |id| async move { Message(id) }).await;
        assert_eq!(rv_next(group.clone()).await.unwrap().unwrap().0, 23);
        assert_eq!(rv_pending(group).await, 0);
    });
}

#[test]
fn retry_reuses_its_capture_and_cancels_the_delay() {
    crate::run(async {
        let mut seen = Vec::new();
        let value = rv_retry(3, 0, 0, async |n| {
            seen.push(n);
            if n < 3 {
                Err("again".into())
            } else {
                Ok(n)
            }
        })
        .await;
        assert_eq!(value, Ok(3));
        assert_eq!(seen, [1, 2, 3]);

        // Emitted programs use the exported macro, including in submitted jobs.
        let direct = tokio::spawn(async {
            let mut attempts = Vec::new();
            let result = rustv_modules::__rustv_attempts!(3, 0, 0, async |n| {
                attempts.push(n);
                if n < 3 {
                    Err("again".into())
                } else {
                    Ok(n)
                }
            })
            .await;
            (result, attempts)
        })
        .await
        .unwrap();
        assert_eq!(direct, (value, seen));
        let cancelled = rv_cancellation().await;
        rv_cancel(cancelled.clone()).await;
        let mut called = false;
        let skipped = rustv_modules::__rustv_attempts!(cancelled, 2, 1, 10, async |_| {
            called = true;
            Ok::<_, String>(12)
        })
        .await;
        assert_eq!(skipped, Ok(None));
        assert!(!called);

        let token = rv_cancellation().await;
        let stop = token.clone();
        let mut count = 0;
        let work = rv_retry_until(token, 5, 60000, 60000, async |_| {
            count += 1;
            Err::<(), _>("again".into())
        });
        {
            let mut retry = std::pin::pin!(work);
            std::future::poll_fn(|cx| {
                assert!(retry.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            })
            .await;
            rv_cancel(stop).await;
            assert_eq!(retry.await, Ok(None));
        }
        assert_eq!(count, 1);
    });
}
