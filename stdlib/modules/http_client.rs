// SPDX-License-Identifier: GPL-3.0-only
//! Reusable outbound requests and a shared, bounded response cursor.
use super::Response;
use crate::task_channels::{rv_cancel, rv_cancellation, Cancellation};
use hyper::body::Bytes;
use reqwest::{
    header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE},
    Method, Url,
};
use rustv_std::{prelude::TaskFuture, RvList};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, OwnedSemaphorePermit, Semaphore},
    time::{timeout_at, Instant},
};

#[derive(Clone)]
pub struct Client {
    transport: reqwest::Client,
    slots: Arc<Semaphore>,
    timeout: Duration,
}

pub fn rv_client(maximum_active: u64, timeout_ms: u64) -> TaskFuture<Result<Client, String>> {
    Box::pin(async move {
        let limit = usize::try_from(maximum_active).map_err(|_| "HTTP capacity too large")?;
        if limit == 0 || limit > Semaphore::MAX_PERMITS {
            return Err("invalid HTTP client capacity".into());
        }
        let timeout = Duration::from_millis(timeout_ms);
        if timeout_ms == 0 || Instant::now().checked_add(timeout).is_none() {
            return Err("invalid HTTP client timeout".into());
        }
        let transport = rustv_std::worker(move || {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .pool_max_idle_per_host(limit)
                .build()
                .map_err(transport_error)
        })
        .await?;
        Ok(Client {
            transport,
            slots: Arc::new(Semaphore::new(limit)),
            timeout,
        })
    })
}

fn transport_error(error: reqwest::Error) -> String {
    error.without_url().to_string()
}

#[derive(Clone)]
pub struct Call {
    method: Method,
    address: Url,
    headers: HeaderMap,
    content: Option<(Bytes, &'static str)>,
}

pub async fn rv_request(method: String, address: String) -> Result<Call, String> {
    let method = Method::from_bytes(method.to_ascii_uppercase().as_bytes())
        .map_err(|_| "invalid HTTP method")?;
    let mut address = Url::parse(&address).map_err(|e| e.to_string())?;
    if !matches!(address.scheme(), "http" | "https") || address.host().is_none() {
        return Err("expected an absolute HTTP or HTTPS URL".into());
    }
    if !address.username().is_empty() || address.password().is_some() {
        return Err("omit credentials from the request URL".into());
    }
    address.set_fragment(None);
    Ok(Call {
        method,
        address,
        headers: HeaderMap::new(),
        content: None,
    })
}

pub async fn rv_query(mut call: Call, name: String, value: String) -> Call {
    call.address.query_pairs_mut().append_pair(&name, &value);
    call
}

pub async fn rv_set_header(mut call: Call, name: String, value: String) -> Result<Call, String> {
    let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| "invalid HTTP header name")?;
    if matches!(
        name.as_str(),
        "connection"
            | "content-length"
            | "host"
            | "keep-alive"
            | "proxy-connection"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
    ) {
        return Err("transport controls this HTTP header".into());
    }
    let mut value = HeaderValue::from_str(&value).map_err(|_| "invalid HTTP header value")?;
    if matches!(
        name.as_str(),
        "authorization" | "proxy-authorization" | "cookie"
    ) {
        value.set_sensitive(true);
    }
    call.headers.insert(name, value);
    Ok(call)
}

pub async fn rv_bytes_body(mut call: Call, body: Arc<[u8]>) -> Call {
    call.content = Some((Bytes::copy_from_slice(&body), "application/octet-stream"));
    call
}

pub async fn rv_text_body(mut call: Call, body: String) -> Call {
    call.content = Some((body.into(), "text/plain; charset=utf-8"));
    call
}

pub async fn rv_json_body<T: serde::Serialize>(mut call: Call, value: T) -> Result<Call, String> {
    let bytes = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
    call.content = Some((bytes.into(), "application/json"));
    Ok(call)
}

pub async fn rv_form_body(mut call: Call, fields: RvList<(String, String)>) -> Call {
    let mut encoded = url::form_urlencoded::Serializer::new(String::new());
    for (name, value) in fields.elements() {
        encoded.append_pair(&name, &value);
    }
    call.content = Some((encoded.finish().into(), "application/x-www-form-urlencoded"));
    call
}

struct Download {
    response: reqwest::Response,
    deadline: Instant,
    remaining: u64,
    _slot: OwnedSemaphorePermit,
}

struct Cursor {
    live: Option<Download>,
    // Received chunks stay here until a read returns successfully. Dropping
    // a pending reader must not consume bytes on behalf of the next one.
    buffered: Vec<u8>,
    start: usize,
    failure: Option<String>,
}

#[derive(Clone)]
pub struct Stream {
    pub p_status: u64,
    pub p_length: Option<u64>,
    headers: Arc<HeaderMap>,
    cursor: Arc<Mutex<Cursor>>,
    stop: Cancellation,
}

const TIMEOUT: &str = "HTTP request timed out";
const CLOSED: &str = "HTTP response closed";
const TOO_LARGE: &str = "response exceeds byte limit";

pub fn rv_open(
    client: Client,
    call: Call,
    maximum_bytes: u64,
) -> TaskFuture<Result<Stream, String>> {
    Box::pin(async move {
        // One deadline covers the permit, response headers and body.
        let deadline = Instant::now()
            .checked_add(client.timeout)
            .ok_or("invalid HTTP timeout")?;
        let slot = timeout_at(deadline, client.slots.acquire_owned())
            .await
            .map_err(|_| TIMEOUT)?
            .map_err(|_| "HTTP client unavailable")?;
        let mut request = client.transport.request(call.method, call.address);
        if let Some((bytes, default_type)) = call.content {
            if !call.headers.contains_key(CONTENT_TYPE) {
                request = request.header(CONTENT_TYPE, default_type);
            }
            request = request.body(bytes);
        }
        let response = timeout_at(deadline, request.headers(call.headers).send())
            .await
            .map_err(|_| TIMEOUT)?
            .map_err(transport_error)?;
        let length = response.content_length();
        if length.is_some_and(|size| size > maximum_bytes) {
            return Err(TOO_LARGE.into());
        }
        let status = response.status().as_u16() as u64;
        let headers = Arc::new(response.headers().clone());
        let live = (length != Some(0)).then_some(Download {
            response,
            deadline,
            remaining: maximum_bytes,
            _slot: slot,
        });
        Ok(Stream {
            p_status: status,
            p_length: length,
            headers,
            cursor: Arc::new(Mutex::new(Cursor {
                live,
                buffered: Vec::new(),
                start: 0,
                failure: None,
            })),
            stop: rv_cancellation().await,
        })
    })
}

pub async fn rv_stream_header(stream: Stream, name: String) -> Option<String> {
    stream.headers.get(name)?.to_str().ok().map(str::to_owned)
}

pub async fn rv_header_values(stream: Stream, name: String) -> RvList<String> {
    RvList::from_vec(
        stream
            .headers
            .get_all(name)
            .iter()
            .filter_map(|value| value.to_str().ok().map(str::to_owned))
            .collect(),
    )
}

impl Cursor {
    fn fail(&mut self, error: String) -> String {
        self.live = None;
        self.buffered = Vec::new();
        self.start = 0;
        self.failure = Some(error.clone());
        error
    }

    async fn pull(&mut self, stop: &Cancellation) -> Result<bool, String> {
        if let Some(reason) = &self.failure {
            return Err(reason.clone());
        }
        let Some(job) = self.live.as_mut() else {
            return Ok(false);
        };
        loop {
            if Instant::now() >= job.deadline {
                return Err(self.fail(TIMEOUT.into()));
            }
            let frame = tokio::select! {
                biased;
                _ = stop.wait() => return Err(self.fail(CLOSED.into())),
                next = timeout_at(job.deadline, job.response.chunk()) => next,
            };
            let bytes = match frame {
                Err(_) => return Err(self.fail(TIMEOUT.into())),
                Ok(Err(e)) => return Err(self.fail(transport_error(e))),
                Ok(Ok(None)) => {
                    self.live = None;
                    return Ok(false);
                }
                Ok(Ok(Some(bytes))) if bytes.is_empty() => continue,
                Ok(Ok(Some(bytes))) => bytes,
            };
            let Some(left) = job.remaining.checked_sub(bytes.len() as u64) else {
                return Err(self.fail(TOO_LARGE.into()));
            };
            job.remaining = left;
            if self.buffered.try_reserve(bytes.len()).is_err() {
                return Err(self.fail("response too large for memory".into()));
            }
            self.buffered.extend_from_slice(&bytes);
            // The transport reports the exact remaining body length when
            // known. Release capacity on the final frame, even if the reader
            // never asks for EOF. The byte limit alone cannot tell us this.
            if job.response.content_length() == Some(0) {
                self.live = None;
            }
            return Ok(true);
        }
    }
}

pub fn rv_read_chunk(
    stream: Stream,
    maximum: u64,
) -> TaskFuture<Result<Option<Arc<[u8]>>, String>> {
    Box::pin(async move {
        if maximum == 0 {
            return Err("chunk size must be positive".into());
        }
        let mut cursor = stream.cursor.lock().await;
        if cursor.buffered.is_empty() && !cursor.pull(&stream.stop).await? {
            return Ok(None);
        }
        let chunk = &cursor.buffered[cursor.start..];
        let size = chunk
            .len()
            .min(usize::try_from(maximum).unwrap_or(usize::MAX));
        let data = Arc::from(&chunk[..size]);
        cursor.start += size;
        if cursor.start == cursor.buffered.len() {
            cursor.buffered.clear();
            cursor.start = 0;
        }
        Ok(Some(data))
    })
}

async fn remaining(stream: Stream) -> Result<Vec<u8>, String> {
    let mut cursor = stream.cursor.lock().await;
    // Compact at most once when switching from chunk to whole-body reads.
    let start = std::mem::take(&mut cursor.start);
    cursor.buffered.drain(..start);
    while cursor.pull(&stream.stop).await? {}
    let data = std::mem::take(&mut cursor.buffered);
    Ok(data)
}

pub fn rv_read_bytes(stream: Stream) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(async move { remaining(stream).await.map(Arc::from) })
}

pub fn rv_read_text(stream: Stream) -> TaskFuture<Result<String, String>> {
    Box::pin(async move { String::from_utf8(remaining(stream).await?).map_err(|e| e.to_string()) })
}

pub async fn rv_read_json<T: serde::de::DeserializeOwned>(stream: Stream) -> Result<T, String> {
    crate::json::rv_decode(rv_read_text(stream).await?).await
}

pub fn rv_close(stream: Stream) -> TaskFuture<()> {
    Box::pin(async move {
        // Wake a reader before waiting for the mutex it might be holding.
        rv_cancel(stream.stop).await;
        stream.cursor.lock().await.fail(CLOSED.into());
    })
}

pub fn rv_send(
    client: Client,
    call: Call,
    maximum_bytes: u64,
) -> TaskFuture<Result<Response, String>> {
    Box::pin(async move {
        let stream = rv_open(client, call, maximum_bytes).await?;
        Ok(Response {
            p_status: stream.p_status,
            headers: (*stream.headers).clone(),
            p_body: rv_read_text(stream).await?,
        })
    })
}
