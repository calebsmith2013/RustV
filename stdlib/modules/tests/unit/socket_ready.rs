// SPDX-License-Identifier: GPL-3.0-only
#[cfg(unix)]
use super::unix_poll::control_pair;
#[cfg(windows)]
use super::windows_poll::control_pair;
use super::socket_ready::wait;
use std::{
    future::Future,
    io::{Read, Write},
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
    let (reader, mut writer) = control_pair().unwrap();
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
    let (reader, writer) = control_pair().unwrap();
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

#[test]
fn abandoning_a_datagram_read_preserves_the_next_packet() {
    use super::socket_ready::perform;
    use std::{net::UdpSocket, task::Poll};
    let listener = Arc::new(UdpSocket::bind("127.0.0.1:0").unwrap());
    listener.set_nonblocking(true).unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let peer = sender.local_addr().unwrap();
    let mut packet = [0; 3];
    let (pending, stale) = mpsc::channel();
    let prior = Waker::from(Arc::new(Notify(pending)));
    let mut read = Box::pin(perform(&listener, false, |s| s.recv_from(&mut packet)));
    assert!(read.as_mut().poll(&mut Context::from_waker(&prior)).is_pending());
    drop(read);
    drop(prior);
    assert_eq!(stale.recv_timeout(Duration::from_secs(10)), Err(mpsc::RecvTimeoutError::Disconnected));

    let (signal, ready) = mpsc::channel();
    let wake = Waker::from(Arc::new(Notify(signal)));
    let mut cx = Context::from_waker(&wake);
    for bytes in [b"one".as_slice(), b"", b"two"] {
        let mut next = Box::pin(perform(&listener, false, |s| s.recv_from(&mut packet)));
        assert!(next.as_mut().poll(&mut cx).is_pending());
        assert_eq!(sender.send_to(bytes, address).unwrap(), bytes.len());
        let read = loop {
            ready.recv_timeout(Duration::from_secs(10)).unwrap();
            if let Poll::Ready(value) = next.as_mut().poll(&mut cx) { break value.unwrap(); }
        };
        drop(next);
        assert_eq!(read, (bytes.len(), peer));
        assert_eq!(&packet[..read.0], bytes);
    }
}

#[test]
fn two_waiters_share_a_listener_without_accepting_after_cancellation() {
    use super::socket_ready::perform;
    use std::{net::{TcpListener, TcpStream}, task::Poll};
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").unwrap());
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let (tx, rx) = mpsc::channel();
    let wake = Waker::from(Arc::new(Notify(tx)));
    let mut cx = Context::from_waker(&wake);
    let next = || Box::pin(perform(&listener, false, TcpListener::accept));
    let mut first = next();
    let mut second = next();
    assert!(first.as_mut().poll(&mut cx).is_pending());
    assert!(second.as_mut().poll(&mut cx).is_pending());
    let client = TcpStream::connect(address).unwrap();
    rx.recv_timeout(Duration::from_secs(10)).unwrap();
    drop(first);
    let (stream, peer) = loop {
        if let Poll::Ready(result) = second.as_mut().poll(&mut cx) {
            break result.unwrap();
        }
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
    };
    assert_eq!(peer, client.local_addr().unwrap());
    assert_eq!(stream.local_addr().unwrap(), address);
    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
}
