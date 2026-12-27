// SPDX-License-Identifier: GPL-3.0-only
use super::unix_ready::wait;
use std::{
    future::Future,
    io::{Read, Write},
    os::unix::net::UnixStream,
    sync::{
        mpsc::{self, Sender},
        Arc,
    },
    task::{Context, Wake, Waker},
    time::Duration,
};

struct Notify(Sender<()>);
impl Wake for Notify {
    fn wake(self: Arc<Self>) {
        let _ = self.0.send(());
    }
}

#[test]
fn a_pending_read_moves_to_the_new_waker_without_consuming_data() {
    let (reader, mut writer) = UnixStream::pair().unwrap();
    reader.set_nonblocking(true).unwrap();
    let reader = Arc::new(reader);
    let mut future = Box::pin(wait(&reader, false));
    let (send, old) = mpsc::channel();
    let initial = Waker::from(Arc::new(Notify(send)));
    assert!(future
        .as_mut()
        .poll(&mut Context::from_waker(&initial))
        .is_pending());
    let (send, ready) = mpsc::channel();
    let current = Waker::from(Arc::new(Notify(send)));
    let mut cx = Context::from_waker(&current);
    assert!(future.as_mut().poll(&mut cx).is_pending());
    writer.write_all(b"r").unwrap();
    ready.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(old.try_recv().is_err());
    assert!(matches!(
        future.as_mut().poll(&mut cx),
        std::task::Poll::Ready(Ok(()))
    ));
    let mut byte = [0];
    (&*reader).read_exact(&mut byte).unwrap();
    assert_eq!(&byte, b"r");
}

#[test]
fn abandoned_interests_release_the_caller_and_do_not_steal_a_wakeup() {
    let (reader, writer) = UnixStream::pair().unwrap();
    let reader = Arc::new(reader);
    for _ in 0..512 {
        let (send, closed) = mpsc::channel();
        let waker = Waker::from(Arc::new(Notify(send)));
        let mut interest = Box::pin(wait(&reader, false));
        assert!(interest
            .as_mut()
            .poll(&mut Context::from_waker(&waker))
            .is_pending());
        drop(interest);
        drop(waker);
        assert_eq!(
            closed.recv_timeout(Duration::from_secs(10)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }
    let (send, ready) = mpsc::channel();
    let waker = Waker::from(Arc::new(Notify(send)));
    let mut cx = Context::from_waker(&waker);
    let mut reading = Box::pin(wait(&reader, false));
    let mut writing = Box::pin(wait(&reader, true));
    assert!(reading.as_mut().poll(&mut cx).is_pending());
    assert!(writing.as_mut().poll(&mut cx).is_pending());
    ready.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(
        writing.as_mut().poll(&mut cx),
        std::task::Poll::Ready(Ok(()))
    ));
    assert!(reading.as_mut().poll(&mut cx).is_pending());
    drop(writer);
    ready.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(
        reading.as_mut().poll(&mut cx),
        std::task::Poll::Ready(Ok(()))
    ));
}
