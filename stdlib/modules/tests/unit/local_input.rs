// SPDX-License-Identifier: GPL-3.0-only
use super::LocalInput;
use std::{future::{poll_fn, Future}, task::Poll, time::Duration};

fn duplex(_: usize) -> (super::Socket, std::os::unix::net::UnixStream) {
    let (reader, writer) = std::os::unix::net::UnixStream::pair().unwrap();
    reader.set_nonblocking(true).unwrap();
    (super::Socket(std::sync::Arc::new(reader)), writer)
}

async fn send(peer: &mut std::os::unix::net::UnixStream, bytes: &[u8]) {
    std::io::Write::write_all(peer, bytes).unwrap();
}

#[test]
fn local_retry_retains_partial_utf8_and_following_lines() {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        let (stream, mut peer) = duplex(32);
        let mut reader = LocalInput::new(stream);
        send(&mut peer, b"a\xe9\x9b").await;
        {
            let mut wait = std::pin::pin!(reader.next(8));
            poll_fn(|cx| {
                assert!(wait.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            }).await;
        }
        assert_eq!(reader.pending, b"a\xe9\x9b");
        assert!(tokio::time::timeout(Duration::from_millis(1), reader.next(8)).await.is_err());
        send(&mut peer, b"\xaa\r\nb\n\nlast\r").await;
        drop(peer);
        assert_eq!(reader.next(4).await.unwrap_err().to_string(), "local socket frame exceeds size limit");
        assert_eq!(reader.next(5).await.unwrap().as_deref(), Some("a雪"));
        assert_eq!(reader.next(1).await.unwrap().as_deref(), Some("b"));
        assert_eq!(reader.next(0).await.unwrap().as_deref(), Some(""));
        assert_eq!(reader.next(5).await.unwrap().as_deref(), Some("last"));
        assert_eq!(reader.next(0).await.unwrap(), None);
    });
}

impl super::LocalBytes for &[u8] {
    async fn append(&mut self, data: &mut Vec<u8>, maximum: usize) -> std::io::Result<usize> {
        let (part, rest) = self.split_at(self.len().min(maximum));
        data.extend_from_slice(part);
        *self = rest;
        Ok(part.len())
    }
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

#[test]
fn standalone_local_streams_keep_partial_input_and_serialize_whole_lines() {
    use super::{connection, rv_local_read_line, rv_local_write_line, Wait};
    use std::{io::Write, os::unix::net::UnixStream, process::ExitCode};
    let result = rustv_std::prelude::parallel::run_app(Box::pin(async {
        let (socket, mut peer) = UnixStream::pair().unwrap();
        socket.set_nonblocking(true).unwrap();
        let input = connection(std::sync::Arc::new(socket), Wait::v_Unlimited);
        peer.write_all(b"t\xe9\x9b").unwrap();
        {
            let mut partial = std::pin::pin!(rv_local_read_line(input.clone(), 10));
            poll_fn(|cx| {
                assert!(partial.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            })
            .await;
        }
        peer.write_all(b"\xaa\r\nnext\n").unwrap();
        assert_eq!(
            rv_local_read_line(input.clone(), 10)
                .await
                .unwrap()
                .as_deref(),
            Some("t雪")
        );
        assert_eq!(
            rv_local_read_line(input.clone(), 4)
                .await
                .unwrap()
                .as_deref(),
            Some("next")
        );

        peer.set_nonblocking(true).unwrap();
        let output = connection(std::sync::Arc::new(peer), Wait::v_Unlimited);
        let first = "a".repeat(1024 * 1024);
        let second = "b".repeat(1024 * 1024);
        let write =
            |stream, text| rustv_std::launch_job(Box::pin(rv_local_write_line(stream, text)));
        let a = write(output.clone(), first.clone());
        let b = write(output, second.clone());
        let read = || rv_local_read_line(input.clone(), 1024 * 1024);
        let left = read().await.unwrap().unwrap();
        let right = read().await.unwrap().unwrap();
        assert!((left == first && right == second) || (left == second && right == first));
        a.await.unwrap().unwrap();
        b.await.unwrap().unwrap();
        assert_eq!(read().await.unwrap(), None);
        ExitCode::SUCCESS
    }));
    assert_eq!(result, ExitCode::SUCCESS);
}

#[cfg(any(
    target_vendor = "apple",
    all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "x86",
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "riscv32"
        )
    )
))]
#[test]
fn standalone_unix_connect_keeps_native_paths_and_reports_missing_peers() {
    use super::{
        rv_local_accept, rv_local_bind, rv_local_connect, rv_local_read_line, rv_local_write_line,
    };
    use std::{os::unix::ffi::OsStrExt, process::ExitCode};
    let result = rustv_std::prelude::parallel::run_app(Box::pin(async {
        let folder = rustv_temp::Entry::directory(std::path::Path::new("."), "dial").unwrap();
        #[cfg(target_vendor = "apple")]
        let name = folder.path().join("雪");
        #[cfg(not(target_vendor = "apple"))]
        let name = folder.path().join(std::ffi::OsStr::from_bytes(b"s\xff"));
        assert!(rv_local_connect(name.clone(), 1500)
            .await
            .unwrap()
            .is_none());
        let listener = rv_local_bind(name.clone()).await.unwrap().unwrap();
        assert!(rv_local_accept(listener.clone(), 0)
            .await
            .unwrap()
            .is_none());
        let client = rv_local_connect(name, 1500).await.unwrap().unwrap();
        let server = rv_local_accept(listener, 1500).await.unwrap().unwrap();
        rv_local_write_line(client, "hello".into()).await.unwrap();
        assert_eq!(
            rv_local_read_line(server, 5).await.unwrap().as_deref(),
            Some("hello")
        );
        let long = folder.path().join("x".repeat(200));
        assert!(rv_local_connect(long, 1500).await.is_err());
        let invalid = folder
            .path()
            .join(std::ffi::OsStr::from_bytes(b"prefix\0suffix"));
        assert!(rv_local_connect(invalid, 1500).await.is_err());
        ExitCode::SUCCESS
    }));
    assert_eq!(result, ExitCode::SUCCESS);
}

#[cfg(all(
    target_os = "linux",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "riscv64",
        target_arch = "riscv32"
    )
))]
#[test]
fn a_full_listener_queue_times_out_and_stays_bound() {
    use super::{rv_local_accept, rv_local_bind, rv_local_connect};
    use std::{os::fd::AsRawFd, process::ExitCode};
    unsafe extern "C" {
        fn listen(socket: std::ffi::c_int, backlog: std::ffi::c_int) -> std::ffi::c_int;
    }
    let result = rustv_std::prelude::parallel::run_app(Box::pin(async {
        let folder = rustv_temp::Entry::directory(std::path::Path::new("."), "busy").unwrap();
        let name = folder.path().join("s");
        let server = rv_local_bind(name.clone()).await.unwrap().unwrap();
        // SAFETY: the listener owns the descriptor throughout this call.
        assert_eq!(unsafe { listen(server.listener.as_raw_fd(), 0) }, 0);
        let first = rv_local_connect(name.clone(), 1000).await.unwrap().unwrap();
        let error = rv_local_connect(name.clone(), 20).await.err().unwrap();
        assert_eq!(error, "local socket operation timed out");
        assert!(rv_local_bind(name.clone()).await.unwrap().is_none());
        let peer = rv_local_accept(server.clone(), 1000)
            .await
            .unwrap()
            .unwrap();
        drop((first, peer));
        let next = rv_local_connect(name, 1000).await.unwrap().unwrap();
        assert!(rv_local_accept(server, 1000).await.unwrap().is_some());
        drop(next);
        ExitCode::SUCCESS
    }));
    assert_eq!(result, ExitCode::SUCCESS);
}
