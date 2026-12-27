// SPDX-License-Identifier: GPL-3.0-only
use super::task_buffer::channel;
use std::{
    future::Future,
    pin::Pin,
    sync::{atomic::{AtomicUsize, Ordering}, Arc},
    task::{Context, Poll, Wake, Waker},
    time::Duration,
};

#[derive(Default)]
struct Signal(AtomicUsize);

impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn poll<F: Future>(job: &mut Pin<Box<F>>, signal: &Arc<Signal>) -> Poll<F::Output> {
    let waker = Waker::from(signal.clone());
    job.as_mut().poll(&mut Context::from_waker(&waker))
}

#[test]
fn cancelled_head_passes_a_vacancy_to_the_next_writer() {
    let (tx, mut rx) = channel(1);
    tx.try_send(0).unwrap();
    let mut a = Box::pin(tx.send(1));
    let mut b = Box::pin(tx.send(2));
    let mut c = Box::pin(tx.send(3));
    let first = Arc::new(Signal::default());
    let second = Arc::new(Signal::default());
    let third = Arc::new(Signal::default());
    assert!(poll(&mut a, &first).is_pending());
    assert!(poll(&mut b, &second).is_pending());
    assert!(poll(&mut c, &third).is_pending());
    drop(b);
    assert_eq!(rx.try_recv(), Ok(0));
    assert_eq!(first.0.load(Ordering::SeqCst), 1);
    assert!(tx.try_send(4).is_err());
    assert!(poll(&mut c, &third).is_pending());
    assert_eq!(third.0.load(Ordering::SeqCst), 0);
    drop(a);
    assert_eq!(third.0.load(Ordering::SeqCst), 1);
    assert_eq!(second.0.load(Ordering::SeqCst), 0);
    assert!(matches!(poll(&mut c, &third), Poll::Ready(Ok(()))));
    assert_eq!(rx.try_recv(), Ok(3));
    assert_eq!(tx.capacity(), 1);
}

#[test]
fn replacing_or_cancelling_a_read_does_not_take_a_message() {
    let (tx, mut rx) = channel(2);
    let a = Arc::new(Signal::default());
    let b = Arc::new(Signal::default());
    let mut read = Box::pin(rx.recv());
    assert!(poll(&mut read, &a).is_pending());
    assert!(poll(&mut read, &b).is_pending());
    assert_eq!(Arc::strong_count(&a), 1);
    drop(read);
    assert_eq!(Arc::strong_count(&b), 1);
    let mut next = Box::pin(rx.recv());
    assert!(poll(&mut next, &b).is_pending());
    tx.try_send("held").unwrap();
    assert_eq!(b.0.load(Ordering::SeqCst), 1);
    drop(next);
    assert_eq!(rx.try_recv(), Ok("held"));
    let mut final_read = Box::pin(rx.recv());
    assert!(poll(&mut final_read, &a).is_pending());
    let other = tx.clone();
    drop(tx);
    assert_eq!(a.0.load(Ordering::SeqCst), 0);
    drop(other);
    assert_eq!(a.0.load(Ordering::SeqCst), 1);
    assert_eq!(poll(&mut final_read, &a), Poll::Ready(None));
}

#[test]
fn vacancies_chain_and_closure_returns_pending_values() {
    let (tx, mut rx) = channel(2);
    tx.try_send(0).unwrap();
    tx.try_send(1).unwrap();
    let mut a = Box::pin(tx.send(2));
    let mut b = Box::pin(tx.send(3));
    let mut c = Box::pin(tx.send(4));
    let mut d = Box::pin(tx.send(5));
    let one = Arc::new(Signal::default());
    let two = Arc::new(Signal::default());
    for job in [&mut a, &mut b, &mut c, &mut d] {
        assert!(poll(job, &one).is_pending());
    }
    assert!(poll(&mut b, &two).is_pending());
    assert_eq!(rx.try_recv(), Ok(0));
    assert_eq!(rx.try_recv(), Ok(1));
    assert_eq!(one.0.load(Ordering::SeqCst), 1);
    assert!(matches!(poll(&mut a, &one), Poll::Ready(Ok(()))));
    assert_eq!(two.0.load(Ordering::SeqCst), 1);
    assert!(matches!(poll(&mut b, &two), Poll::Ready(Ok(()))));
    rx.close();
    rx.close();
    assert_eq!(one.0.load(Ordering::SeqCst), 3);
    assert!(tx.is_closed());
    assert!(matches!(poll(&mut c, &one), Poll::Ready(Err(e)) if e.0 == 4));
    assert!(matches!(poll(&mut d, &one), Poll::Ready(Err(e)) if e.0 == 5));
    assert_eq!(rx.try_recv(), Ok(2));
    assert_eq!(rx.try_recv(), Ok(3));
    assert!(rx.try_recv().is_err());
}

#[test]
fn discarded_messages_can_reenter_the_queue() {
    struct Value(Box<dyn Fn()>);
    impl Drop for Value {
        fn drop(&mut self) { (self.0)(); }
    }

    let (tx, mut rx) = channel(1);
    let count = Arc::new(AtomicUsize::new(0));
    let observer = count.clone();
    let check = tx.clone();
    assert!(tx.try_send(Value(Box::new(move || {
        assert!(check.is_closed());
        assert_eq!(check.capacity(), 1);
        observer.fetch_add(1, Ordering::SeqCst);
    }))).is_ok());
    rx.close();
    assert_eq!(count.load(Ordering::SeqCst), 0);
    drop(rx);
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn timeout_preserves_the_pending_payload() {
    tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
        let (tx, mut rx) = channel(1);
        tx.try_send(1).unwrap();
        let error = tx.send_timeout(2, Duration::from_millis(1)).await.unwrap_err();
        assert!(matches!(error, tokio::sync::mpsc::error::SendTimeoutError::Timeout(2)));
        assert_eq!(rx.try_recv(), Ok(1));
        tx.send_timeout(3, Duration::from_secs(3)).await.unwrap();
        drop(rx);
        let error = tx.send_timeout(4, Duration::from_secs(3)).await.unwrap_err();
        assert!(matches!(error, tokio::sync::mpsc::error::SendTimeoutError::Closed(4)));
    });
}

#[test]
fn concurrent_writers_keep_per_sender_order() {
    tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_time()
        .build().unwrap().block_on(async {
        tokio::time::timeout(Duration::from_secs(45), async {
            for capacity in [1, 7, 256] {
                let (tx, mut rx) = channel(capacity);
                let mut producers = Vec::new();
                for id in 0..6 {
                    let writer = tx.clone();
                    producers.push(tokio::spawn(async move {
                        for n in 0..512 {
                            writer.send((id, n)).await.unwrap();
                        }
                    }));
                }
                drop(tx);
                let mut next = [0; 6];
                while let Some((id, n)) = rx.recv().await {
                    assert_eq!(next[id], n);
                    next[id] += 1;
                }
                for job in producers { job.await.unwrap(); }
                assert_eq!(next, [512; 6]);
            }
        }).await.expect("all producers and the reader must make progress");
    });
}
