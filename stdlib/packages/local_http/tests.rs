// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::io::{Read, Write};

fn run(job: impl std::future::Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(job);
}

fn exchange(port: u64, request: String) -> JoinHandle<String> {
    tokio::task::spawn_blocking(move || {
        let mut stream = std::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port as u16)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    })
}

#[test]
fn limits_and_shutdown() {
    run(async {
        assert_eq!(listen(65536).await.err().as_deref(), Some("port out of range"));
        let site = listen(0).await.unwrap();
        assert!(site.p_port > 0);
        assert!(listen(site.p_port).await.is_err());
        assert!(next(site.clone(), 1).await.unwrap().is_none());
        assert_eq!(
            next(site.clone(), 86_400_001).await.err().as_deref(),
            Some("timeout exceeds one day")
        );
        shutdown(site.clone()).await.unwrap();
        shutdown(site.clone()).await.unwrap();
        assert_eq!(next(site, 0).await.err().as_deref(), Some("listener closed"));
    });
}

#[test]
fn routing_and_single_use_replies() {
    run(async {
        let site = listen(0).await.unwrap();
        let port = site.p_port;
        for method in ["GET", "HEAD"] {
            let client = exchange(
                port,
                format!(
                    "{method} /report%20page?q=one%20two HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
                ),
            );
            let req = next(site.clone(), 2000).await.unwrap().unwrap();
            assert_eq!(req.p_path, "/report%20page");
            assert_eq!(req.p_query, "q=one%20two");
            assert_eq!(req.p_method, method);
            let response = page(200, "text".into(), "café".into()).unwrap();
            reply(req.clone(), response.clone()).unwrap();
            assert_eq!(reply(req, response).unwrap_err(), "request already answered");
            let answer = client.await.unwrap();
            let (head, body) = answer.split_once("\r\n\r\n").unwrap();
            assert!(head.starts_with("HTTP/1.1 200"));
            assert!(head.to_lowercase().contains("cache-control: no-store"));
            assert!(head.to_lowercase().contains("content-length: 5"));
            assert_eq!(body, if method == "HEAD" { "" } else { "café" });
        }
        shutdown(site).await.unwrap();
    });
}

#[test]
fn rejected_messages_never_reach_application() {
    run(async {
        let site = listen(0).await.unwrap();
        let port = site.p_port;
        for (request, code) in [
            (
                "GET / HTTP/1.1\r\nHost: elsewhere.invalid\r\n\r\n".into(),
                400,
            ),
            (
                format!("POST / HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
                405,
            ),
            (
                format!("GET / HTTP/1.1\r\nHost: localhost:{port}\r\nContent-Length: 1\r\n\r\nx"),
                400,
            ),
        ] {
            let answer = exchange(port, request).await.unwrap();
            assert!(answer.starts_with(&format!("HTTP/1.1 {code}")), "{answer}");
        }
        assert!(next(site.clone(), 5).await.unwrap().is_none());
        shutdown(site).await.unwrap();
    });
}

#[test]
fn dropped_request_and_simultaneous_connections() {
    run(async {
        let site = listen(0).await.unwrap();
        let port = site.p_port;
        let one = exchange(
            port,
            format!("GET /one HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
        );
        let two = exchange(
            port,
            format!("GET /two HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
        );
        let first = next(site.clone(), 2000).await.unwrap().unwrap();
        let second = next(site.clone(), 2000).await.unwrap().unwrap();
        for req in [first, second] {
            if req.p_path == "/two" {
                reply(req, page(200, "json".into(), "{}".into()).unwrap()).unwrap();
            }
        }
        shutdown(site).await.unwrap();
        assert!(one.await.unwrap().starts_with("HTTP/1.1 503"));
        assert!(two.await.unwrap().ends_with("\r\n\r\n{}"));
    });
}

#[test]
fn checked_responses() {
    for status in [0, 100, 199, 204, 205, 304, 600, u64::MAX] {
        assert!(page(status, "text".into(), "body".into()).is_err());
    }
    assert!(page(200, "other".into(), "".into()).is_err());
    assert!(page(200, "text".into(), "x".repeat(MAX_BYTES + 1)).is_err());
    assert!(page(204, "text".into(), "".into()).is_ok());
}

#[test]
fn strict_loopback_headers_and_empty_bodies() {
    run(async {
        let site = listen(0).await.unwrap();
        let port = site.p_port;
        let line = format!("GET / HTTP/1.1\r\nHost: localhost:{port}\r\n");
        for (request, status) in [
            (format!("{line}Host: localhost:{port}\r\n\r\n"), 400),
            (
                format!("{line}Transfer-Encoding: chunked\r\n\r\n0\r\n\r\n"),
                400,
            ),
            (format!("{line}{}\r\n", "X-Header: val\r\n".repeat(64)), 431),
            (
                format!("GET http://localhost:{port}/ HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
                400,
            ),
            (
                format!("PUT / HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
                405,
            ),
        ] {
            let text = exchange(port, request).await.unwrap().to_ascii_lowercase();
            assert!(text.starts_with(&format!("http/1.1 {status}")), "{text}");
            assert!(text.contains("cache-control: no-store\r\n"));
            assert!(text.contains("x-content-type-options: nosniff\r\n"));
            assert!(text.contains("cross-origin-resource-policy: same-origin\r\n"));
            assert!(text.contains("content-security-policy: default-src 'none'"));
            if status == 405 {
                assert!(text.contains("allow: get, head\r\n"));
            }
        }
        assert!(next(site.clone(), 5).await.unwrap().is_none());
        shutdown(site).await.unwrap();
    });
}

#[test]
fn stale_requests_are_skipped_and_lost_connections_are_distinct() {
    run(async {
        fn pending(path: &str) -> (Request, task_buffer::Receiver<Page>) {
            let (tx, rx) = task_buffer::channel(1);
            (Request {
                p_method: "GET".into(),
                p_path: path.into(),
                p_query: String::new(),
                send: Arc::new(Mutex::new(Some(tx))),
            }, rx)
        }
        let (queue, mut requests) = task_buffer::channel(2);
        let (dropped, closed) = pending("/old");
        drop(closed);
        let (live, mut response) = pending("/new");
        queue.try_send(dropped.clone()).unwrap();
        queue.try_send(live).unwrap();
        drop(queue);
        let mut waiting = Waiting(&mut requests);
        let req = application::rv__local_receive(&mut waiting).await.unwrap();
        assert_eq!(req.p_path, "/new");
        assert_eq!(reply(dropped, plain(200, "lost")).unwrap_err(), "connection closed");
        reply(req, plain(200, "ready")).unwrap();
        assert_eq!(&*response.recv().await.unwrap().body, "ready");
        assert_eq!(
            application::rv__local_receive(&mut waiting).await.err().as_deref(),
            Some("listener closed")
        );
    });
}

#[test]
fn interrupted_shutdown_leaves_the_worker_joinable() {
    run(async {
        use std::future::poll_fn;
        use std::task::Poll;

        let (_sender, requests) = task_buffer::channel(1);
        let (stop, mut stopped) = task_buffer::channel(1);
        let (finish, mut finishing) = task_buffer::channel(1);
        let task = tokio::spawn(async move {
            finishing.recv().await.unwrap();
            Err("drain failed".into())
        });
        let site = Listener {
            p_port: 0,
            state: Arc::new(State {
                requests: AsyncMutex::new(requests),
                shutdown: AsyncMutex::new(Some(Worker { stop: Some(stop), task })),
            }),
        };
        let mut first = shutdown(site.clone());
        poll_fn(|cx| {
            assert!(first.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        }).await;
        assert_eq!(stopped.try_recv(), Ok(()));
        drop(first);

        let mut retry = shutdown(site.clone());
        poll_fn(|cx| {
            assert!(retry.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        }).await;
        finish.try_send(()).unwrap();
        assert_eq!(retry.await.unwrap_err(), "drain failed");
        shutdown(site).await.unwrap();
    });
}
