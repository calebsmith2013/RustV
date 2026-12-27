// SPDX-License-Identifier: GPL-3.0-only
use super::task_clock::{race, timeout, timeout_at};
use std::{
    cell::Cell,
    future::{pending, poll_fn, ready, Future},
    rc::Rc,
    task::Poll,
    time::Duration,
};
use rustv_std::budget::{attempt, now, pause as advance};
use std::process::ExitCode;

// Use the same thread and virtual timers as a RustV test, including for
// inputs that cannot cross threads. Keep foreign runtime tests in rustv_std.
pub(crate) fn run(test: impl Future<Output = ()> + 'static) {
    let status = rustv_std::test_clock::run(Box::pin(async move {
        test.await;
        ExitCode::SUCCESS
    }));
    assert_eq!(status, ExitCode::SUCCESS);
}

#[test]
fn delays_before_the_first_poll_count_toward_the_deadline() {
    run(async {
        let limit = Duration::from_secs(3);
        let at = now() + limit;
        let delayed = timeout(limit, pending::<()>());
        advance(Duration::from_secs(2)).await;
        assert!(delayed.await.is_err());
        assert_eq!(now(), at);
        advance(Duration::from_secs(1)).await;
        let before = now();
        assert!(timeout_at(at, pending::<()>()).await.is_err());
        assert_eq!(before, now());
    })
}

#[test]
fn a_ready_value_can_beat_an_expired_timer_but_not_a_stop_signal() {
    run(async {
        let expired = now();
        advance(Duration::from_secs(1)).await;
        struct Owned(Rc<Cell<usize>>);
        let state = Rc::new(Cell::new(0));
        let output = timeout_at(expired, ready(Owned(state.clone())))
            .await
            .unwrap();
        assert!(Rc::ptr_eq(&state, &output.0));
        assert_eq!(timeout(Duration::MAX, ready(7)).await, Ok(7));
        let job = async {
            state.set(1);
            9
        };
        assert_eq!(race(job, ready(()), true).await, None);
        assert_eq!(state.get(), 0);
        assert_eq!(race(ready(9), ready(()), false).await, Some(9));
        assert_eq!(race(pending::<()>(), ready(()), false).await, None);
    })
}

#[test]
fn a_busy_job_cannot_starve_the_expired_timer() {
    run(async {
        let at = now();
        advance(Duration::from_secs(1)).await;
        let polls = Cell::new(0);
        let busy = poll_fn(|cx| {
            polls.set(polls.get() + 1);
            assert!(polls.get() < 3, "job used the timer budget");
            while attempt(cx, |_| Poll::Ready(())).is_ready() {}
            Poll::<()>::Pending
        });
        assert!(timeout_at(at, busy).await.is_err());
        assert_eq!(polls.get(), 1);
    })
}

#[test]
fn cancellation_drops_both_pending_inputs() {
    struct Guard<'a>(&'a Cell<usize>);
    impl Drop for Guard<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    run(async {
        let released = Cell::new(0);
        let wait = || async {
            let _guard = Guard(&released);
            pending::<()>().await
        };
        let mut job = Box::pin(race(wait(), wait(), false));
        poll_fn(|cx| {
            assert!(job.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
        assert_eq!(released.get(), 0);
        drop(job);
        assert_eq!(released.get(), 2);
    })
}
