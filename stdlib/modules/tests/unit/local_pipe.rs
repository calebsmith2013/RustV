// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::{
    future::Future,
    pin::pin,
    process::ExitCode,
    task::{Context, Wake, Waker},
};

struct Token;
impl Wake for Token {
    fn wake(self: Arc<Self>) {}
}

fn test_path(label: &str) -> PathBuf {
    PathBuf::from(format!("rustv-pipe-{label}-{}", std::process::id()))
}

#[test]
fn caller_timeout_releases_waker_and_preserves_pipe_operation() {
    let name = pipe_name(&test_path("retry")).unwrap();
    let pipe = Pipe::server(&name, true).unwrap();
    let mut accepting = pipe.connect().unwrap();
    let token = Arc::new(Token);
    {
        let waker = Waker::from(token.clone());
        let mut wait = pin!(accepting.wait());
        assert!(wait
            .as_mut()
            .poll(&mut Context::from_waker(&waker))
            .is_pending());
    }
    assert_eq!(Arc::strong_count(&token), 1);
    let client = Pipe::client(&name).unwrap();
    rustv_std::block_on(async {
        accepting.wait().await.unwrap();
        let mut pending = pipe.read(4).unwrap();
        {
            let waker = Waker::from(token.clone());
            let mut wait = pin!(pending.wait());
            assert!(wait
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending());
        }
        assert_eq!(Arc::strong_count(&token), 1);
        assert_eq!(client.write(b"data").await.unwrap(), 4);
        let (bytes, n) = pending.wait().await.unwrap();
        assert_eq!(&bytes[..n], b"data");
        let mut stopped = pipe.read(4).unwrap();
        pipe.close();
        assert!(stopped.wait().await.is_err());
        assert!(pipe.read(4).is_err());
    });
}

#[test]
fn preconnected_pipe_preserves_split_utf8_and_applies_new_read_limit() {
    let name = pipe_name(&test_path("page")).unwrap();
    let server = Pipe::server(&name, true).unwrap();
    let client = Pipe::client(&name).unwrap();
    rustv_std::block_on(async {
        server.connect().unwrap().await.unwrap();
        let mut line = LocalInput::new(Input {
            pipe: server,
            read: None,
        });
        assert_eq!(client.write(b"a\xe9\x9b").await.unwrap(), 3);
        // The first page must complete before cancellation of the next
        // page. A single poll need not consume a queued Windows read.
        let n = line.stream.append(&mut line.pending, 8).await.unwrap();
        assert_eq!(n, 3);
        {
            let waker = Waker::from(Arc::new(Token));
            let mut read = pin!(line.next(8));
            assert!(read
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending());
        }
        assert_eq!(client.write(b"\xaa\r\nb\n\nlast\r").await.unwrap(), 11);
        drop(client);
        assert_eq!(
            line.next(4).await.unwrap_err().to_string(),
            "local socket frame exceeds size limit"
        );
        assert_eq!(line.next(5).await.unwrap().as_deref(), Some("a雪"));
        assert_eq!(line.next(1).await.unwrap().as_deref(), Some("b"));
        assert_eq!(line.next(0).await.unwrap().as_deref(), Some(""));
        assert_eq!(line.next(5).await.unwrap().as_deref(), Some("last"));
        assert!(line.next(0).await.unwrap().is_none());
    });
}

#[test]
fn large_pipe_lines_do_not_interleave_and_pending_writes_can_stop() {
    let result = rustv_std::prelude::parallel::run_app(Box::pin(async {
        let name = test_path("lines");
        let listener = rv_local_bind(name.clone()).await.unwrap().unwrap();
        assert!(rv_local_accept(listener.clone(), 0)
            .await
            .unwrap()
            .is_none());
        assert!(rv_local_accept(listener.clone(), 10)
            .await
            .unwrap()
            .is_none());
        let client = rv_local_connect(name, 10000).await.unwrap().unwrap();
        let server = rv_local_accept(listener, 10000).await.unwrap().unwrap();
        let a = "a".repeat(256 * 1024);
        let b = "b".repeat(256 * 1024);
        let send =
            |data| rustv_std::launch_job(Box::pin(rv_local_write_line(client.clone(), data)));
        let one = send(a.clone());
        let two = send(b.clone());
        let read = || rv_local_read_line(server.clone(), a.len() as u64);
        let left = read().await.unwrap().unwrap();
        let right = read().await.unwrap().unwrap();
        one.await.unwrap().unwrap();
        two.await.unwrap().unwrap();
        assert!((left == a && right == b) || (left == b && right == a));
        rv_local_timeout(client.clone(), 10).await;
        let blocked = rv_local_write_line(client, "x".repeat(1024 * 1024)).await;
        assert_eq!(blocked.unwrap_err(), "local socket operation timed out");
        drop(server);
        ExitCode::SUCCESS
    }));
    assert_eq!(result, ExitCode::SUCCESS);
}
