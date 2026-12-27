// SPDX-License-Identifier: GPL-3.0-only
use super::{run_socket_test, socket_io as wire};
use std::{
    future::{poll_fn, Future},
    io, pin::Pin,
    task::{Context, Poll},
};
use crate::socket_pair::duplex;
use crate::net::socket_io::AsyncRead;

// Expose a read-only memory source for boundary and tail checks.
impl AsyncRead for &[u8] {
    fn poll_read(
        self: Pin<&mut Self>, _: &mut Context<'_>, buffer: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(io::Read::read(self.get_mut(), buffer))
    }
}

struct Broken;

impl AsyncRead for Broken {
    fn poll_read(
        self: Pin<&mut Self>, _: &mut Context<'_>, _: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(Err(io::Error::from_raw_os_error(123)))
    }
}

#[test]
fn reservation_survives_cancellation_and_read_errors() {
    run_socket_test(async {
        let (mut input, mut output) = duplex(4);
        let mut data = b"prior".to_vec();
        {
            let mut waiting = std::pin::pin!(wire::append(&mut input, &mut data));
            poll_fn(|cx| {
                assert!(waiting.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            }).await;
        }
        assert_eq!(data, b"prior");
        assert_eq!(wire::append(&mut Broken, &mut data).await.unwrap_err().raw_os_error(), Some(123));
        assert_eq!(data, b"prior");
        assert_eq!(wire::send(&mut output, b"more!").await.unwrap(), 4);
        wire::flush(&mut output).await.unwrap();
        assert_eq!(wire::append(&mut input, &mut data).await.unwrap(), 4);
        wire::shutdown(&mut output).await.unwrap();
        assert_eq!(wire::append(&mut input, &mut data).await.unwrap(), 0);
        assert_eq!(data, b"priormore");
    });
}

#[test]
fn append_limits_each_read_without_overwriting_the_tail() {
    run_socket_test(async {
        let mut data = Vec::with_capacity(65536);
        let source = vec![7; 32001];
        let mut input = source.as_slice();
        assert_eq!(wire::append(&mut input, &mut data).await.unwrap(), 16384);
        assert_eq!(wire::append(&mut input, &mut data).await.unwrap(), 15617);
        assert_eq!(data, source);
        let mut out = [9; 4];
        assert_eq!(wire::receive(&mut &b"x"[..], &mut out).await.unwrap(), 1);
        assert_eq!(out, [b'x', 9, 9, 9]);
    });
}

#[test]
fn pending_receive_does_not_hold_the_writer() {
    run_socket_test(async {
        let (socket, mut peer) = duplex(4);
        let (mut input, mut output) = wire::split(socket);
        let mut buf = [0; 4];
        {
            let mut read = std::pin::pin!(wire::receive(&mut input, &mut buf));
            poll_fn(|cx| {
                assert!(read.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            }).await;
            assert_eq!(wire::send(&mut output, b"ping").await.unwrap(), 4);
            wire::flush(&mut output).await.unwrap();
            let mut data = [0; 4];
            assert_eq!(wire::receive(&mut peer, &mut data).await.unwrap(), 4);
            assert_eq!(&data, b"ping");
            wire::shutdown(&mut output).await.unwrap();
            assert_eq!(wire::receive(&mut peer, &mut data).await.unwrap(), 0);
            assert_eq!(wire::send(&mut peer, b"pong").await.unwrap(), 4);
            assert_eq!(read.await.unwrap(), 4);
        }
        assert_eq!(&buf, b"pong");
    });
}

#[test]
fn joined_stream_uses_independent_input_and_output() {
    use std::io::IoSlice;
    use crate::net::socket_io::AsyncWrite;
    run_socket_test(async {
        let (mut sender, input) = duplex(3);
        let (output, mut receiver) = duplex(4);
        let vectored = output.is_write_vectored();
        let (mut reader, mut writer) = wire::split(wire::join(input, output));
        assert_eq!(writer.is_write_vectored(), vectored);
        assert_eq!(wire::send(&mut sender, b"abc").await.unwrap(), 3);
        let mut buf = [0; 5];
        assert_eq!(wire::receive(&mut reader, &mut buf).await.unwrap(), 3);
        assert_eq!(&buf[..3], b"abc");
        let parts = [IoSlice::new(b"12"), IoSlice::new(b"345")];
        let n = poll_fn(|cx| Pin::new(&mut writer).poll_write_vectored(cx, &parts)).await.unwrap();
        assert_eq!(n, if vectored { 4 } else { 2 });
        wire::flush(&mut writer).await.unwrap();
        wire::shutdown(&mut writer).await.unwrap();
        assert_eq!(wire::receive(&mut receiver, &mut buf).await.unwrap(), n);
        assert_eq!(&buf[..n], &b"12345"[..n]);
        assert_eq!(wire::receive(&mut receiver, &mut buf).await.unwrap(), 0);
    });
}

#[test]
fn negotiated_read_stops_at_the_requested_byte_and_reports_eof() {
    use super::host::read_flight;
    run_socket_test(async {
        let (mut input, mut output) = duplex(7);
        let expected = (0..16389).map(|n| (n % 251) as u8).collect::<Vec<_>>();
        let send = expected.clone();
        let writer = rustv_std::launch_job(Box::pin(async move {
            super::write_parts(&mut output, &send, b"end", super::WriteEnd::v_Shutdown).await.unwrap();
        }));
        assert!(read_flight(&mut input, 0).await.unwrap().is_empty());
        assert_eq!(&*read_flight(&mut input, 16389).await.unwrap(), expected);
        assert_eq!(&*read_flight(&mut input, 3).await.unwrap(), b"end");
        assert_eq!(read_flight(&mut input, 1).await.unwrap_err(), "early eof");
        writer.await.unwrap();
    });
}
