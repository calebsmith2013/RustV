// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::io::{Read, Write};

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

#[tokio::test]
async fn limits_and_shutdown() {
    assert!(listen(65536).await.is_err());
    let site = listen(0).await.unwrap();
    assert!(site.p_port > 0);
    assert!(listen(site.p_port).await.is_err());
    assert!(next(site.clone(), 1).await.unwrap().is_none());
    assert!(next(site.clone(), 86_400_001).await.is_err());
    shutdown(site.clone()).await.unwrap();
    shutdown(site.clone()).await.unwrap();
    assert!(next(site, 20).await.is_err());
}

#[tokio::test]
async fn routing_and_single_use_replies() {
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
        assert!(reply(req, response).is_err());
        let answer = client.await.unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 200"));
        assert!(head.to_lowercase().contains("cache-control: no-store"));
        assert!(head.to_lowercase().contains("content-length: 5"));
        assert_eq!(body, if method == "HEAD" { "" } else { "café" });
    }
    shutdown(site).await.unwrap();
}

#[tokio::test]
async fn rejected_messages_never_reach_application() {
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
}

#[tokio::test]
async fn dropped_request_and_simultaneous_connections() {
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
