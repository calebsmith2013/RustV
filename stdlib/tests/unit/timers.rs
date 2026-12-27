// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::task::Wake;

struct Signal;
impl Wake for Signal {
    fn wake(self: Arc<Self>) {}
}

fn poll(wait: &mut Alarm, wake: &Waker) -> Poll<()> {
    Pin::new(wait).poll(&mut Context::from_waker(wake))
}

#[test]
fn replacing_a_waker_does_not_requeue_a_timer_or_retain_the_old_task() {
    let clock = Clock::new();
    let at = Instant::now() + Duration::from_secs(3600);
    let mut alarm = Alarm {
        at,
        clock: clock.clone(),
        slot: None,
    };
    let previous = Arc::new(Signal);
    let next = Arc::new(Signal);
    for _ in 0..8 {
        assert!(poll(&mut alarm, &Waker::from(previous.clone())).is_pending());
    }
    assert_eq!(Arc::strong_count(&previous), 2);
    let id = alarm.slot.as_ref().unwrap().0;
    assert!(poll(&mut alarm, &Waker::from(next.clone())).is_pending());
    assert_eq!(alarm.slot.as_ref().unwrap().0, id);
    assert_eq!(Arc::strong_count(&previous), 1);
    assert_eq!(Arc::strong_count(&next), 2);
    drop(alarm);
    assert_eq!(Arc::strong_count(&next), 1);
    let state = clock.state.lock().unwrap();
    assert!(policy::rv__timer_empty(
        state.timers.as_ref().unwrap().clone()
    ));
}

#[test]
fn cancelled_and_expired_waits_leave_no_stale_entries() {
    let clock = Clock::new();
    let due = Instant::now() + Duration::from_secs(3600);
    let mut waits = Vec::new();
    for _ in 0..1024 {
        let mut alarm = Alarm {
            at: due,
            clock: clock.clone(),
            slot: None,
        };
        assert!(poll(&mut alarm, Waker::noop()).is_pending());
        waits.push(alarm);
    }
    for i in (0..waits.len()).rev() {
        drop(waits.swap_remove((i * 17 + 3) % (i + 1)));
    }
    let mut ready = Alarm {
        at: Instant::now(),
        clock: clock.clone(),
        slot: None,
    };
    assert!(poll(&mut ready, Waker::noop()).is_ready());
    assert!(ready.slot.is_none());
    let state = clock.state.lock().unwrap();
    assert!(policy::rv__timer_empty(
        state.timers.as_ref().unwrap().clone()
    ));
}

#[test]
#[cfg(feature = "shared-runtime")]
fn a_paused_embedding_runtime_drives_its_own_sleep() {
    let host = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap();
    host.block_on(async {
        let start = tokio::time::Instant::now();
        let duration = Duration::from_secs(3600);
        let mut alarm = Box::pin(sleep_for(duration));
        assert!(alarm
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        tokio::time::advance(duration).await;
        alarm.await;
        assert_eq!(start.elapsed(), duration);
    });
}

#[test]
#[cfg(feature = "shared-runtime")]
fn the_shared_clock_wakes_sleepers_while_an_older_long_wait_is_live() {
    crate::block_on(async {
        let mut long = Box::pin(sleep_for(Duration::from_secs(3600)));
        assert!(long
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
        let mut jobs = Vec::new();
        for i in 0..128 {
            jobs.push(tokio::spawn(async move {
                let start = Instant::now();
                let span = Duration::from_millis(1 + i % 9);
                sleep_for(span).await;
                assert!(start.elapsed() >= span);
            }));
        }
        let collect = async {
            for job in jobs {
                job.await.unwrap();
            }
        };
        tokio::time::timeout(Duration::from_secs(15), collect)
            .await
            .unwrap();
        drop(long);
    });
}

#[test]
#[cfg(panic = "unwind")]
fn wakers_can_reenter_and_a_panicking_waker_cannot_stop_the_clock() {
    use std::sync::{mpsc, Weak};

    struct Call {
        clock: Weak<Clock>,
        sent: mpsc::Sender<(u64, bool)>,
        id: u64,
    }
    impl Wake for Call {
        fn wake(self: Arc<Self>) {
            let clock = self.clock.upgrade().unwrap();
            let unlocked = clock.state.try_lock().is_ok();
            self.sent.send((self.id, unlocked)).unwrap();
            if self.id == 0 {
                panic!("test host waker");
            }
        }
    }

    // Preload two due entries so both are live before the first wake.
    // A slow machine cannot reverse the order of these two deadlines.
    let clock = Clock::new();
    let at = Instant::now();
    let (sent, received) = mpsc::channel();
    {
        let mut state = clock.state.lock().unwrap();
        for id in 0..2 {
            let call = Call {
                clock: Arc::downgrade(&clock),
                sent: sent.clone(),
                id,
            };
            let (next, _) = policy::rv__timer_arm(
                state.timers.take().unwrap(),
                at,
                Arc::new(Waker::from(Arc::new(call))),
            );
            state.timers = Some(next);
        }
        state.running = true;
    }
    drop(std::thread::spawn(move || clock.run()));
    for id in 0..2 {
        assert_eq!(
            received.recv_timeout(Duration::from_secs(15)).unwrap(),
            (id, true)
        );
    }
}
