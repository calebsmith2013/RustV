// SPDX-License-Identifier: GPL-3.0-only
use super::*;

// A high-water mark is enough storage for any subsequent mix of live
// and cancelled jobs. Do not clone either the links or the payloads.
#[test]
fn recycle_work_without_moving_the_remaining_jobs() {
    struct Token(usize);
    let mut jobs = Work::new();
    for i in 0..256 {
        jobs.post(Token(i));
    }
    let backing = |jobs: &Work<Token>| jobs.order.as_ref().unwrap().p_links.as_slice().as_ptr();
    let original = backing(&jobs);
    let slots = jobs.payloads.as_ptr();
    let removed = jobs.discard(|token| token.0 % 3 != 1);
    assert_eq!(removed.len(), 171);
    for token in removed {
        jobs.post(token);
    }
    assert_eq!(backing(&jobs), original);
    assert_eq!(jobs.payloads.as_ptr(), slots);
    let expected = (0..256)
        .filter(|i| i % 3 == 1)
        .chain((0..256).filter(|i| i % 3 != 1));
    for id in expected {
        let Poll::Ready(Some(Token(value))) = jobs.poll(true) else {
            panic!("lost job");
        };
        assert_eq!(value, id);
        assert_eq!(backing(&jobs), original);
    }
    assert!(matches!(jobs.poll(false), Poll::Pending));
    assert!(matches!(jobs.poll(true), Poll::Ready(None)));
}

// A discarded future might acquire the same lock in Drop.
#[test]
fn cancel_outside_the_waiting_lock() {
    struct Probe(Arc<Mutex<Work<Probe>>>);
    impl Drop for Probe {
        fn drop(&mut self) {
            assert!(self.0.try_lock().is_ok());
        }
    }
    let queue = Arc::new(Mutex::new(Work::new()));
    for _ in 0..20 {
        queue.lock().unwrap().post(Probe(queue.clone()));
    }
    let removed = queue.lock().unwrap().discard(|_| true);
    assert_eq!(removed.len(), 20);
    drop(removed);
    assert_eq!(Arc::strong_count(&queue), 1);
}
