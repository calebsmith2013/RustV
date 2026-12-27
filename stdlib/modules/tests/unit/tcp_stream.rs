// SPDX-License-Identifier: GPL-3.0-only
use super::tcp_stream::TcpStream;
use std::{
    io::{self, IoSlice, Read, Write},
    net::{Shutdown, TcpListener, TcpStream as Client},
    pin::Pin,
    sync::{mpsc, Arc},
    task::{Context, Poll, Wake, Waker},
    time::Duration,
};
use crate::net::socket_io::{AsyncRead, AsyncWrite};

const LIMIT: Duration = Duration::from_secs(10);

struct Notify(mpsc::Sender<()>);
impl Wake for Notify {
    fn wake(self: Arc<Self>) {
        let _ = self.0.send(());
    }
}

fn channel() -> (Waker, mpsc::Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    (Waker::from(Arc::new(Notify(tx))), rx)
}

fn pair() -> (TcpStream, Client) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = Client::connect(listener.local_addr().unwrap()).unwrap();
    client.set_read_timeout(Some(LIMIT)).unwrap();
    client.set_write_timeout(Some(LIMIT)).unwrap();
    let (socket, _) = listener.accept().unwrap();
    (TcpStream::from_std(socket).unwrap(), client)
}

#[test]
fn cancelled_read_replaces_the_buffer_and_waker_while_writes_continue() {
    let (mut stream, mut peer) = pair();
    let (old, stale) = channel();
    let mut first = [0xa5; 4];
    assert!(Pin::new(&mut stream)
        .poll_read(
            &mut Context::from_waker(&old),
            &mut first
        )
        .is_pending());
    drop(old);
    let (wake, ready) = channel();
    let mut cx = Context::from_waker(&wake);
    let mut bytes = [0; 1];
    assert!(Pin::new(&mut stream)
        .poll_read(&mut cx, &mut bytes)
        .is_pending());
    assert_eq!(
        stale.recv_timeout(LIMIT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
    for part in [b"hi".as_slice(), b"!"] {
        let slices = [IoSlice::new(b""), IoSlice::new(part)];
        let mut sent = 0;
        while sent < part.len() {
            let result = if sent == 0 {
                Pin::new(&mut stream).poll_write_vectored(&mut cx, &slices)
            } else {
                Pin::new(&mut stream).poll_write(&mut cx, &part[sent..])
            };
            match result {
                Poll::Ready(Ok(0)) => panic!("empty write"),
                Poll::Ready(n) => sent += n.unwrap(),
                Poll::Pending => ready.recv_timeout(LIMIT).unwrap(),
            }
        }
    }
    for _ in 0..2 {
        assert!(matches!(
            Pin::new(&mut stream).poll_shutdown(&mut cx),
            Poll::Ready(Ok(()))
        ));
    }
    let Poll::Ready(Err(e)) = Pin::new(&mut stream).poll_write(&mut cx, b"!") else {
        panic!("write after shutdown");
    };
    assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
    let mut data = Vec::new();
    peer.read_to_end(&mut data).unwrap();
    assert_eq!(data, b"hi!");
    peer.write_all(b"y").unwrap();
    peer.shutdown(Shutdown::Write).unwrap();
    loop {
        ready.recv_timeout(LIMIT).unwrap();
        if let Poll::Ready(value) = Pin::new(&mut stream).poll_read(&mut cx, &mut bytes) {
            assert_eq!(value.unwrap(), 1);
            break;
        }
    }
    assert_eq!(&bytes, b"y");
    assert_eq!(first, [0xa5; 4]);
}

#[test]
fn a_full_send_buffer_does_not_block_the_read_half() {
    let (mut stream, mut peer) = pair();
    let (write, _) = channel();
    let block = [3; 65536];
    let mut sent = 0;
    loop {
        match Pin::new(&mut stream).poll_write(&mut Context::from_waker(&write), &block) {
            Poll::Pending => break,
            Poll::Ready(result) => {
                let count = result.unwrap();
                assert!(count > 0);
                sent += count;
                assert!(sent < 128 * 1024 * 1024);
            }
        }
    }
    assert_ne!(sent, 0);
    let (read, ready) = channel();
    let mut cx = Context::from_waker(&read);
    let mut bytes = [0; 1];
    peer.write_all(b"r").unwrap();
    loop {
        if let Poll::Ready(value) = Pin::new(&mut stream).poll_read(&mut cx, &mut bytes) {
            assert_eq!(value.unwrap(), 1);
            break;
        }
        ready.recv_timeout(LIMIT).unwrap();
    }
    assert_eq!(&bytes, b"r");
    let (write, ready) = channel();
    let mut cx = Context::from_waker(&write);
    let reader = std::thread::spawn(move || {
        let mut count = 0;
        let mut buf = [0; 32768];
        while count < sent {
            let n = peer.read(&mut buf[..(sent - count).min(32768)]).unwrap();
            assert!(n > 0 && buf[..n].iter().all(|&byte| byte == 3));
            count += n;
        }
        let mut last = [0];
        peer.read_exact(&mut last).unwrap();
        assert_eq!(last, [4]);
    });
    loop {
        if let Poll::Ready(value) = Pin::new(&mut stream).poll_write(&mut cx, &[4]) {
            assert_eq!(value.unwrap(), 1);
            break;
        }
        ready.recv_timeout(LIMIT).unwrap();
    }
    reader.join().unwrap();
}

#[test]
fn outbound_tries_each_endpoint_and_checks_connection_errors() {
    rustv_std::block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let destination = listener.local_addr().unwrap();
        let empty = TcpStream::open_all(Vec::new()).await.err().unwrap();
        assert_eq!(empty.kind(), io::ErrorKind::InvalidInput);
        let invalid = "127.0.0.1:0".parse().unwrap();
        assert!(TcpStream::open_all(vec![invalid]).await.is_err());
        let stream = TcpStream::open_all(vec![invalid, destination]).await.unwrap();
        assert_eq!(stream.peer_addr().unwrap(), destination);
        assert_eq!(stream.local_addr().unwrap(), listener.accept().unwrap().1);
    });
}

#[test]
fn outbound_supports_ipv6_when_loopback_is_available() {
    let Ok(listener) = TcpListener::bind("[::1]:0") else { return };
    let address = listener.local_addr().unwrap();
    let stream = rustv_std::block_on(TcpStream::open_all(vec![address])).unwrap();
    assert_eq!(stream.peer_addr().unwrap(), address);
    assert_eq!(stream.local_addr().unwrap(), listener.accept().unwrap().1);
}
