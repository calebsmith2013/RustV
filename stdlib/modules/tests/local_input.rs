// SPDX-License-Identifier: GPL-3.0-only
use super::LocalInput;
use std::{future::{poll_fn, Future}, task::Poll, time::Duration};
use tokio::io::{duplex, AsyncWriteExt};

#[test]
fn local_retry_retains_partial_utf8_and_following_lines() {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        let (stream, mut peer) = duplex(32);
        let mut reader = LocalInput::new(stream);
        peer.write_all(b"a\xe9\x9b").await.unwrap();
        {
            let mut wait = std::pin::pin!(reader.next(8));
            poll_fn(|cx| {
                assert!(wait.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            }).await;
        }
        assert_eq!(reader.pending, b"a\xe9\x9b");
        assert!(tokio::time::timeout(Duration::from_millis(1), reader.next(8)).await.is_err());
        peer.write_all(b"\xaa\r\nb\n\nlast\r").await.unwrap();
        peer.shutdown().await.unwrap();
        assert_eq!(reader.next(4).await.unwrap_err().to_string(), "local socket frame exceeds size limit");
        assert_eq!(reader.next(5).await.unwrap().as_deref(), Some("a雪"));
        assert_eq!(reader.next(1).await.unwrap().as_deref(), Some("b"));
        assert_eq!(reader.next(0).await.unwrap().as_deref(), Some(""));
        assert_eq!(reader.next(5).await.unwrap().as_deref(), Some("last"));
        assert_eq!(reader.next(0).await.unwrap(), None);
    });
}

#[test]
fn local_retry_handles_long_frames_and_consumes_invalid_text_once() {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        let mut data = vec![b'x'; 131073];
        data.extend_from_slice(b"\n\xff\nend\n");
        let mut reader = LocalInput::new(data.as_slice());
        assert!(reader.next(8192).await.is_err());
        assert_eq!(reader.next(131073).await.unwrap().unwrap().len(), 131073);
        assert!(reader.pending.capacity() <= 65536);
        assert_eq!(reader.next(4).await.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(reader.next(3).await.unwrap().as_deref(), Some("end"));
        assert!(reader.next(0).await.unwrap().is_none());
    });
}
