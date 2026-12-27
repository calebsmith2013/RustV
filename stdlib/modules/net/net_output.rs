// SPDX-License-Identifier: GPL-3.0-only
//! Keep the original I/O error and both borrowed slices across partial writes.
use super::protocol::{rv__tcp_output, rv__TcpWrite as Step, rv__WriteIssue as Issue};
pub(crate) use super::protocol::rv__TcpEnd as End;
use std::io;
use super::socket_io;
use crate::net::socket_io::AsyncWrite;

struct Writer<'a, W: ?Sized> {
    stream: &'a mut W,
    prefix: &'a [u8],
    payload: &'a [u8],
    failure: Option<io::Error>,
}

impl<W: AsyncWrite + Unpin + Send + ?Sized> rustv_std::RvAction<(Step,), Option<u64>> for Writer<'_, W> {
    async fn rv_invoke(&mut self, (step,): (Step,)) -> Option<u64> {
        let result = match step {
            Step::v_Prefix(at) => socket_io::send(self.stream, &self.prefix[at as usize..]).await,
            Step::v_Payload(at) => socket_io::send(self.stream, &self.payload[at as usize..]).await,
            Step::v_Flush => socket_io::flush(self.stream).await.map(|_| 0),
            Step::v_Shutdown => socket_io::shutdown(self.stream).await.map(|_| 0),
        };
        match result {
            Ok(count) => Some(count as u64),
            Err(error) => {
                self.failure = Some(error);
                None
            }
        }
    }
}

pub(crate) async fn write_parts<W: AsyncWrite + Unpin + Send + ?Sized>(
    stream: &mut W, prefix: &[u8], payload: &[u8], end: End,
) -> io::Result<()> {
    let mut writer = Writer { stream, prefix, payload, failure: None };
    let status = rv__tcp_output(prefix.len() as u64, payload.len() as u64, end, &mut writer).await;
    match status {
        Ok(()) => Ok(()),
        Err(Issue::v_Transport) => Err(writer.failure.expect("write failed without a transport error")),
        Err(Issue::v_Stalled) => Err(io::ErrorKind::WriteZero.into()),
        Err(Issue::v_Overshoot) => Err(io::Error::other("socket write exceeded the buffer size")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{pin::Pin, task::{Context, Poll}};

    #[derive(Default)]
    struct Short {
        data: Vec<u8>,
        stop: Option<usize>,
        stalled: bool,
        flushes: usize,
        shutdowns: usize,
    }

    impl AsyncWrite for Short {
        fn poll_write(mut self: Pin<&mut Self>, _: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
            assert!(!bytes.is_empty());
            if self.stalled { return Poll::Ready(Ok(0)); }
            if self.stop == Some(self.data.len()) {
                return Poll::Ready(Err(io::Error::from_raw_os_error(123)));
            }
            self.data.push(bytes[0]);
            Poll::Ready(Ok(1))
        }
        fn poll_flush(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            self.flushes += 1;
            Poll::Ready(Ok(()))
        }
        fn poll_shutdown(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            self.shutdowns += 1;
            Poll::Ready(Err(io::Error::from_raw_os_error(124)))
        }
    }

    #[test]
    fn one_byte_writes_keep_order_and_preserve_native_errors() {
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
            let mut out = Short::default();
            crate::http_listener::write_request(&mut out, b"ab", b"cde").await.unwrap();
            assert_eq!(out.data, b"abcde");
            assert_eq!(out.flushes, 1);
            out.stop = Some(8);
            let failed = write_parts(&mut out, b"12", b"345", End::v_Flush).await.unwrap_err();
            assert_eq!(failed.raw_os_error(), Some(123));
            assert_eq!(out.data, b"abcde123");
            assert_eq!(out.flushes, 1);
            let failed = write_parts(&mut out, &[], &[], End::v_Shutdown).await.unwrap_err();
            assert_eq!(failed.raw_os_error(), Some(124));
            assert_eq!(out.shutdowns, 1);
            out.stalled = true;
            let failed = write_parts(&mut out, &[], b"x", End::v_Keep).await.unwrap_err();
            assert_eq!(failed.kind(), io::ErrorKind::WriteZero);
        });
    }
}
