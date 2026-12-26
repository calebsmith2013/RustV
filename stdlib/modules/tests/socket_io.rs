// SPDX-License-Identifier: GPL-3.0-only
use super::{run_socket_test, socket_io as wire};
use std::{
    future::{poll_fn, Future},
    io, pin::Pin,
    task::{Context, Poll},
};
use tokio::io::{duplex, AsyncRead, ReadBuf};

struct Broken;

impl AsyncRead for Broken {
    fn poll_read(
        self: Pin<&mut Self>, _: &mut Context<'_>, _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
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
