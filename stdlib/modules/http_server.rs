// SPDX-License-Identifier: GPL-3.0-only
//! Small HTTP/1 services. Keep transport state out of the request passed to
//! RustV. Dropping the serving task also cancels its in-flight connections.
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE, LOCATION};
use hyper::{server::conn::http1, service::service_fn, StatusCode};
use hyper_util::rt::TokioIo;
use std::{convert::Infallible, future::Future, net::SocketAddr, sync::Arc, time::Duration};
use tokio::{net::TcpListener, task::JoinSet};

#[derive(Clone)]
pub struct Listener {
    pub p_address: String,
    socket: Arc<TcpListener>,
    limit: usize,
}

#[derive(Clone)]
pub struct Request {
    pub p_method: String,
    pub p_path: String,
    pub p_query: String,
    pub p_body: Arc<[u8]>,
    headers: HeaderMap,
}

#[derive(Clone)]
pub struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

pub async fn rv_listen(address: String, max_bytes: u64) -> Result<Listener, String> {
    let address = address.parse::<SocketAddr>().map_err(|_| {
        "http.listen needs a numeric IP address and port such as 127.0.0.1:8000".to_owned()
    })?;
    let limit = usize::try_from(max_bytes).map_err(|_| "request byte limit too large")?;
    let socket = TcpListener::bind(address)
        .await
        .map_err(|e| e.to_string())?;
    let address = socket.local_addr().map_err(|e| e.to_string())?;
    Ok(Listener {
        p_address: address.to_string(),
        socket: Arc::new(socket),
        limit,
    })
}

pub async fn rv_request_header(request: Request, name: String) -> Option<String> {
    request.headers.get(name)?.to_str().ok().map(String::from)
}

fn reply(status: u64, content_type: HeaderValue, body: Bytes) -> Result<Reply, String> {
    if !(200..=599).contains(&status) {
        return Err("expected a final HTTP status in 200..=599".into());
    }
    if !body.is_empty() && matches!(status, 204 | 205 | 304) {
        return Err("this status requires an empty body".into());
    }
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, content_type);
    Ok(Reply {
        status: StatusCode::from_u16(status as u16).map_err(|e| e.to_string())?,
        headers,
        body,
    })
}

pub async fn rv_plain(status: u64, body: String) -> Result<Reply, String> {
    reply(
        status,
        HeaderValue::from_static("text/plain; charset=utf-8"),
        body.into(),
    )
}

pub async fn rv_reply(status: u64, content_type: String, body: Arc<[u8]>) -> Result<Reply, String> {
    let kind = HeaderValue::from_str(&content_type).map_err(|_| "invalid content type")?;
    reply(status, kind, Bytes::from_owner(body))
}

pub async fn rv_with_header(
    mut response: Reply,
    name: String,
    value: String,
) -> Result<Reply, String> {
    let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| "invalid HTTP header name")?;
    match name.as_str() {
        "connection" | "content-length" | "transfer-encoding" | "upgrade" | "te" | "trailer"
        | "keep-alive" | "proxy-connection" => {
            return Err("HTTP framing is handled by the server".into())
        }
        _ => {}
    }
    let value = HeaderValue::from_str(&value).map_err(|_| "invalid HTTP header value")?;
    response
        .headers
        .try_insert(name, value)
        .map_err(|e| e.to_string())?;
    Ok(response)
}

pub async fn rv_redirect(status: u64, location: String) -> Result<Reply, String> {
    if !matches!(status, 301 | 302 | 303 | 307 | 308) || location.trim().is_empty() {
        return Err("expected a redirect status and a nonempty location".into());
    }
    let location = HeaderValue::from_str(&location).map_err(|_| "invalid HTTP location")?;
    let mut response = rv_plain(status, String::new()).await?;
    response.headers.insert(LOCATION, location);
    Ok(response)
}

type Outgoing = hyper::Response<Full<Bytes>>;

fn failure(status: StatusCode) -> Outgoing {
    let mut response = Outgoing::new(Full::new(Bytes::new()));
    *response.status_mut() = status;
    response
}

async fn dispatch<F, Fut>(input: hyper::Request<Incoming>, limit: usize, handler: &F) -> Outgoing
where
    F: Fn(Request) -> Fut,
    Fut: Future<Output = Result<Reply, String>>,
{
    use hyper::body::Body;
    let (parts, body) = input.into_parts();
    if body.size_hint().lower() > limit as u64 {
        return failure(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let body = match Limited::new(body, limit).collect().await {
        Ok(body) => body.to_bytes(),
        Err(error) if error.is::<LengthLimitError>() => {
            return failure(StatusCode::PAYLOAD_TOO_LARGE)
        }
        Err(_) => return failure(StatusCode::BAD_REQUEST),
    };
    let request = Request {
        p_method: parts.method.as_str().to_owned(),
        p_path: parts.uri.path().to_owned(),
        p_query: parts.uri.query().unwrap_or_default().to_owned(),
        p_body: body.as_ref().into(),
        headers: parts.headers,
    };
    // A handler error is private to the process. Do not reflect its text.
    let Ok(reply) = handler(request).await else {
        return failure(StatusCode::INTERNAL_SERVER_ERROR);
    };
    let mut response = Outgoing::new(Full::new(reply.body));
    *response.status_mut() = reply.status;
    *response.headers_mut() = reply.headers;
    response
}

pub async fn rv_serve<F, Fut>(
    listener: Listener,
    max_connections: u64,
    handler: F,
) -> Result<(), String>
where
    F: Fn(Request) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<Reply, String>> + Send + 'static,
{
    let handler = Arc::new(handler);
    let mut active = JoinSet::new();
    let mut remaining = max_connections;
    loop {
        while active.try_join_next().is_some() {}
        if active.len() >= 32 {
            active.join_next().await;
        }
        let (stream, _) = listener.socket.accept().await.map_err(|e| e.to_string())?;
        let handler = handler.clone();
        let limit = listener.limit;
        active.spawn(async move {
            let service = service_fn(move |input| {
                let handler = handler.clone();
                async move { Ok::<_, Infallible>(dispatch(input, limit, handler.as_ref()).await) }
            });
            let connection = http1::Builder::new()
                .keep_alive(false)
                .max_buf_size(32 * 1024)
                .serve_connection(TokioIo::new(stream), service);
            // A stalled client can occupy one slot for at most 30 seconds.
            let _ = tokio::time::timeout(Duration::from_secs(30), connection).await;
        });
        if remaining > 0 {
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
    }
    while active.join_next().await.is_some() {}
    Ok(())
}
