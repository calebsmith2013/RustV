// SPDX-License-Identifier: GPL-3.0-only
use super::{
    task_cache::state,
    task_worker::{current, scope},
};
use std::{
    future::{pending, poll_fn, Future},
    panic::{catch_unwind, AssertUnwindSafe},
    pin::Pin,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    task::{Context, Poll, Waker},
};

fn index<T>(pool: &T) -> Option<u64> {
    current(pool, state::rv__Workers { p_count: 4 })
}

fn poll<F: Future + Unpin>(f: &mut F) -> Poll<F::Output> {
    Pin::new(f).poll(&mut Context::from_waker(Waker::noop()))
}

#[test]
fn worker_follows_the_job_across_threads_and_suspensions() {
    let pool = Arc::new(());
    let other = Arc::new(());
    let check = pool.clone();
    let mut first = true;
    let mut job = scope(
        pool.clone(),
        2,
        poll_fn(move |_| {
            assert_eq!(index(&*check), Some(2));
            assert_eq!(index(&*other), None);
            if std::mem::take(&mut first) {
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        }),
    );
    assert_eq!(index(&*pool), None);
    assert!(poll(&mut job).is_pending());
    assert_eq!(index(&*pool), None);
    std::thread::spawn(move || {
        assert_eq!(index(&*pool), None);
        assert!(poll(&mut job).is_ready());
        assert_eq!(index(&*pool), None);
        drop(job);
        assert_eq!(index(&*pool), None);
    })
    .join()
    .unwrap();
}

#[test]
fn a_panicking_nested_worker_restores_the_enclosing_worker() {
    let pool = Arc::new(0);
    let mut job = scope(pool.clone(), 1, async {
        assert_eq!(index(&*pool), Some(1));
        let mut nested = scope(pool.clone(), 3, async {
            assert_eq!(index(&*pool), Some(3));
            panic!("stop this worker");
        });
        assert!(catch_unwind(AssertUnwindSafe(|| poll(&mut nested))).is_err());
        assert_eq!(index(&*pool), Some(1));
        drop(nested);
        assert_eq!(index(&*pool), Some(1));
        let mut out_of_range = scope(pool.clone(), 4, async { index(&*pool) });
        assert_eq!(poll(&mut out_of_range), Poll::Ready(None));
        assert_eq!(index(&*pool), Some(1));
    });
    assert!(poll(&mut job).is_ready());
    assert_eq!(index(&*pool), None);
}

#[test]
fn cancellation_runs_cleanup_inside_the_right_worker() {
    struct Inspect(Arc<AtomicUsize>);
    impl Drop for Inspect {
        fn drop(&mut self) {
            assert_eq!(index(&*self.0), Some(0));
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let pool = Arc::new(AtomicUsize::new(0));
    for started in [false, true] {
        let guard = Inspect(pool.clone());
        let mut job = scope(pool.clone(), 0, async move {
            let _guard = guard;
            pending::<()>().await
        });
        if started {
            assert!(poll(&mut job).is_pending());
        }
        drop(job);
        assert_eq!(index(&*pool), None);
    }
    assert_eq!(pool.load(Ordering::SeqCst), 2);
}
