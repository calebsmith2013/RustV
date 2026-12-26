// SPDX-License-Identifier: GPL-3.0-only
use super::task_signal::Flag;
use std::{
    future::Future,
    pin::Pin,
    sync::{atomic::{AtomicUsize, Ordering}, Arc, Barrier},
    task::{Context, Poll, Wake, Waker},
};

#[derive(Default)]
struct Counter(AtomicUsize);

impl Wake for Counter {
    fn wake(self: Arc<Self>) { self.0.fetch_add(1, Ordering::SeqCst); }
}

fn poll<F: Future>(job: &mut Pin<Box<F>>, wake: &Arc<impl Wake + Send + Sync + 'static>) -> Poll<F::Output> {
    job.as_mut().poll(&mut Context::from_waker(&Waker::from(wake.clone())))
}

#[test]
fn a_dropped_wait_releases_only_its_current_listener() {
    let flag = Flag::new(false);
    let mut kept = Box::pin(flag.wait());
    let old = Arc::new(Counter::default());
    let new = Arc::new(Counter::default());
    assert!(poll(&mut kept, &old).is_pending());
    assert!(poll(&mut kept, &new).is_pending());
    assert_eq!(Arc::strong_count(&old), 1);
    for _ in 0..4096 {
        let mut lost = Box::pin(flag.wait());
        assert!(poll(&mut lost, &old).is_pending());
        drop(lost);
        assert_eq!(Arc::strong_count(&old), 1);
    }
    assert!(!flag.replace());
    assert!(flag.replace());
    assert_eq!(old.0.load(Ordering::SeqCst), 0);
    assert_eq!(new.0.load(Ordering::SeqCst), 1);
    assert!(poll(&mut kept, &old).is_ready());
    assert!(poll(&mut Box::pin(flag.wait()), &old).is_ready());
    assert!(poll(&mut Box::pin(Flag::new(true).wait()), &old).is_ready());
    assert_eq!(Arc::strong_count(&new), 1);
}

#[test]
fn notification_can_reenter_the_same_signal() {
    struct Reenter(Arc<Flag>);
    impl Wake for Reenter {
        fn wake(self: Arc<Self>) {
            assert!(self.0.replace());
            assert!(poll(&mut Box::pin(self.0.wait()), &self).is_ready());
        }
    }
    let flag = Arc::new(Flag::new(false));
    let wake = Arc::new(Reenter(flag.clone()));
    let mut pending = Box::pin(flag.wait());
    assert!(poll(&mut pending, &wake).is_pending());
    assert!(!flag.replace());
    assert_eq!(Arc::strong_count(&wake), 1);
    assert!(poll(&mut pending, &wake).is_ready());
}

#[test]
fn only_one_publisher_wins_and_no_listener_misses_it() {
    let flags: Vec<_> = (0..1024).map(|_| Flag::new(false)).collect();
    let barrier = Barrier::new(7);
    std::thread::scope(|threads| {
        let jobs: Vec<_> = (0..7).map(|index| threads.spawn({
            let flags = &flags;
            let barrier = &barrier;
            move || {
                let mut elected = 0;
                let mut valid = true;
                for flag in flags {
                    let wake = Arc::new(Counter::default());
                    let mut pending = Box::pin(flag.wait());
                    if index == 0 { valid &= poll(&mut pending, &wake).is_pending(); }
                    barrier.wait();
                    let listening = if index < 4 {
                        poll(&mut pending, &wake).is_pending()
                    } else {
                        if !flag.replace() { elected += 1; }
                        false
                    };
                    barrier.wait();
                    valid &= flag.is_set();
                    if index < 4 {
                        let count = wake.0.load(Ordering::SeqCst);
                        if listening { valid &= count == 1; }
                        if index != 0 && !listening { valid &= count == 0; }
                        valid &= count <= 1;
                        if listening { valid &= poll(&mut pending, &wake).is_ready(); }
                    }
                }
                // Finish the barrier rounds even when a check fails.
                assert!(valid, "listener or publisher {index}");
                elected
            }
        })).collect();
        assert_eq!(jobs.into_iter().map(|job| job.join().unwrap()).sum::<usize>(), flags.len());
    });
}
