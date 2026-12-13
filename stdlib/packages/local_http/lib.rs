// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]
//! Read-only HTTP/1 for local applications. RustV owns route dispatch.
//! Keep protocol processing and asynchronous connection tasks inside the SDK.

use bytes::Bytes;
use http_body_util::Full;
use hyper::{
    body::{Body, Incoming},
    header::{self, HeaderValue},
    server::conn::http1,
    service::service_fn,
    Method, Response, StatusCode,
};
use hyper_util::rt::TokioIo;
use rustv_std::prelude::TaskFuture;
use std::{
    convert::Infallible,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot, Mutex as AsyncMutex},
    task::{JoinHandle, JoinSet},
    time::timeout,
};

#[cfg(test)]
mod tests;

const MAX_CONNECTIONS: usize = 32;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const CONNECTION_TIME: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub struct Page {
    status: StatusCode,
    content_type: &'static str,
    body: Bytes,
}

/// A prepared response is cheap to clone across RustV calls.
pub fn page(status: u64, kind: String, body: String) -> Result<Page, String> {
    let status = u16::try_from(status)
        .ok()
        .filter(|s| (200..600).contains(s))
        .and_then(|s| StatusCode::from_u16(s).ok())
        .ok_or("expected a final HTTP status between 200 and 599")?;
    if body.len() > MAX_BYTES {
        return Err("response exceeds 16 MiB".into());
    }
    if matches!(status.as_u16(), 204 | 205 | 304) && !body.is_empty() {
        return Err("this status requires an empty body".into());
    }
    let content_type = match kind.as_str() {
        "text" => "text/plain; charset=utf-8",
        "html" => "text/html; charset=utf-8",
        "json" => "application/json",
        "css" => "text/css; charset=utf-8",
        _ => return Err("expected text, html, json or css".into()),
    };
    Ok(Page {
        status,
        content_type,
        body: body.into(),
    })
}

fn plain(status: StatusCode, body: &'static str) -> Page {
    Page {
        status,
        content_type: "text/plain; charset=utf-8",
        body: Bytes::from_static(body.as_bytes()),
    }
}

impl Page {
    fn response(self) -> Response<Full<Bytes>> {
        let mut response = Response::new(Full::new(self.body));
        *response.status_mut() = self.status;
        let headers = response.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static(self.content_type),
        );
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        headers.insert(
            "cross-origin-resource-policy",
            HeaderValue::from_static("same-origin"),
        );
        headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
            "default-src 'none'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
        ));
        if self.status == StatusCode::METHOD_NOT_ALLOWED {
            headers.insert(header::ALLOW, HeaderValue::from_static("GET, HEAD"));
        }
        response
    }
}

#[derive(Clone)]
pub struct Request {
    pub p_method: String,
    pub p_path: String,
    pub p_query: String,
    send: Arc<Mutex<Option<oneshot::Sender<Page>>>>,
}

pub fn reply(request: Request, page: Page) -> Result<(), String> {
    let sender = request
        .send
        .lock()
        .map_err(|_| "reply lock failed")?
        .take()
        .ok_or("request already answered")?;
    sender.send(page).map_err(|_| "connection closed".into())
}

async fn dispatch(
    req: hyper::Request<Incoming>,
    port: u16,
    queue: mpsc::Sender<Request>,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let mut hosts = req.headers().get_all(header::HOST).iter();
    let host = hosts
        .next()
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let valid_host = host == format!("127.0.0.1:{port}")
        || host.eq_ignore_ascii_case(&format!("localhost:{port}"))
        || (port == 80 && (host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost")));
    if !valid_host || hosts.next().is_some() || req.uri().authority().is_some() {
        return Ok(plain(StatusCode::BAD_REQUEST, "invalid local host").response());
    }
    if req.method() != Method::GET && req.method() != Method::HEAD {
        return Ok(plain(StatusCode::METHOD_NOT_ALLOWED, "read-only listener").response());
    }
    if !req.body().is_end_stream() {
        return Ok(plain(StatusCode::BAD_REQUEST, "unexpected request body").response());
    }
    let (tx, rx) = oneshot::channel();
    let request = Request {
        p_method: req.method().to_string(),
        p_path: req.uri().path().to_owned(),
        p_query: req.uri().query().unwrap_or_default().to_owned(),
        send: Arc::new(Mutex::new(Some(tx))),
    };
    if queue.try_send(request).is_err() {
        return Ok(plain(StatusCode::SERVICE_UNAVAILABLE, "busy").response());
    }
    let answer = rx
        .await
        .unwrap_or_else(|_| plain(StatusCode::SERVICE_UNAVAILABLE, "unavailable"));
    Ok(answer.response())
}

async fn connection(stream: TcpStream, port: u16, queue: mpsc::Sender<Request>) {
    let service = service_fn(move |req| dispatch(req, port, queue.clone()));
    let mut builder = http1::Builder::new();
    builder
        .keep_alive(false)
        .max_buf_size(16 * 1024)
        .max_headers(64);
    let conn = builder.serve_connection(TokioIo::new(stream), service);
    // A broken or slow client must not terminate the listener.
    let _ = timeout(CONNECTION_TIME, conn).await;
}

async fn serve(
    listener: TcpListener,
    port: u16,
    queue: mpsc::Sender<Request>,
    mut stop: oneshot::Receiver<()>,
) -> Result<(), String> {
    let mut active = JoinSet::new();
    loop {
        tokio::select! {
            biased;
            _ = &mut stop => break,
            _ = active.join_next(), if !active.is_empty() => (),
            result = listener.accept(), if active.len() < MAX_CONNECTIONS => {
                let (stream, _) = result.map_err(|e| e.to_string())?;
                active.spawn(connection(stream, port, queue.clone()));
            }
        }
    }
    drop(listener);
    drop(queue);
    // Finish replies already handed to Hyper. A client that never sent
    // headers cannot hold shutdown open past the grace period.
    let _ = timeout(Duration::from_secs(2), async {
        while active.join_next().await.is_some() {}
    })
    .await;
    Ok(())
}

struct Worker {
    stop: oneshot::Sender<()>,
    task: JoinHandle<Result<(), String>>,
}

struct State {
    requests: AsyncMutex<mpsc::Receiver<Request>>,
    shutdown: AsyncMutex<Option<Worker>>,
}

#[derive(Clone)]
pub struct Listener {
    pub p_port: u64,
    state: Arc<State>,
}

/// Pass zero to let the OS pick an available loopback port.
pub fn listen(port: u64) -> TaskFuture<Result<Listener, String>> {
    Box::pin(async move {
        let port = u16::try_from(port).map_err(|_| "port out of range")?;
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .await
            .map_err(|e| e.to_string())?;
        let port = socket.local_addr().map_err(|e| e.to_string())?.port();
        let (queue, requests) = mpsc::channel(MAX_CONNECTIONS);
        let (tx, rx) = oneshot::channel();
        let task = tokio::spawn(serve(socket, port, queue, rx));
        Ok(Listener {
            p_port: port.into(),
            state: Arc::new(State {
                requests: AsyncMutex::new(requests),
                shutdown: AsyncMutex::new(Some(Worker { stop: tx, task })),
            }),
        })
    })
}

pub fn next(listener: Listener, milliseconds: u64) -> TaskFuture<Result<Option<Request>, String>> {
    Box::pin(async move {
        let receive = async {
            let mut queue = listener.state.requests.lock().await;
            loop {
                let request = queue.recv().await.ok_or("listener closed")?;
                let open = request
                    .send
                    .lock()
                    .map_err(|_| "reply lock failed")?
                    .as_ref()
                    .is_some_and(|s| !s.is_closed());
                if open {
                    return Ok(Some(request));
                }
            }
        };
        if milliseconds == 0 {
            return receive.await;
        }
        if milliseconds > 86_400_000 {
            return Err("timeout exceeds one day".into());
        }
        timeout(Duration::from_millis(milliseconds), receive)
            .await
            .unwrap_or(Ok(None))
    })
}

pub fn shutdown(listener: Listener) -> TaskFuture<Result<(), String>> {
    Box::pin(async move {
        let mut state = listener.state.shutdown.lock().await;
        if let Some(worker) = state.take() {
            let _ = worker.stop.send(());
            worker.task.await.map_err(|e| e.to_string())??;
        }
        Ok(())
    })
}
