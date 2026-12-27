// SPDX-License-Identifier: GPL-3.0-only
//! Reusable outbound requests and a shared, bounded response cursor.
use super::{byte, policy::rustv as policy};
use crate::task_channels::{rv_cancel, rv_cancellation, until, Cancellation};
use rustv_std::{prelude::TaskFuture, RvList};
use std::{sync::Arc, time::Duration};
use crate::task_gate::{Mutex, MutexGuard, Permit, Semaphore};
use crate::task_clock::timeout_at;
use tokio::time::Instant;

#[derive(Clone)]
pub struct Client {
    transport: Pool,
    slots: Arc<Semaphore>,
    timeout: Duration,
}

pub fn rv_client(maximum_active: u64, timeout_ms: u64) -> TaskFuture<Result<Client, String>> {
    Box::pin(async move {
        let limit = policy::rv_client(
            maximum_active,
            timeout_ms,
            usize::MAX as u64,
            Semaphore::MAX_PERMITS as u64,
            |ms| Instant::now().checked_add(Duration::from_millis(ms)).is_some(),
        )? as usize;
        let timeout = Duration::from_millis(timeout_ms);
        Ok(Client {
            transport: Pool::new(Some(maximum_active)),
            slots: Arc::new(Semaphore::new(limit)),
            timeout,
        })
    })
}

#[path = "http_connection.rs"]
mod connection;
use connection::{Incoming, Pool};

#[allow(unused, nonstandard_style)]
mod requests {
    use crate as rustv_modules;
    use rustv_std::prelude::*;

    mod host {
        use super::super::{byte, policy, Client, Pool, Stream};
        use super::rv__Wire as Wire;
        use crate::url::{rustv::rv__url_peer, Value};
        use rustv_std::{prelude::TaskFuture, RvList};
        use std::{sync::Arc, time::Duration};
        use crate::task_clock::timeout_at;
        use tokio::time::Instant;

        pub(super) async fn rv_valid_name(name: String) -> bool {
            crate::http_stream::rv__name(name).await
        }

        pub(super) async fn rv_allowed_header(name: String) -> Result<bool, String> {
            policy::rv__sensitive_header(name)
        }

        pub(super) async fn rv_check_target(
            value: Value,
            anonymous: bool,
            secure: bool,
        ) -> Result<(), String> {
            let (scheme, host, credentials) = crate::url::rustv::rv__url_request(value);
            if anonymous {
                policy::rv__public_target(scheme, host, credentials, secure)
            } else {
                policy::rv__request_target(scheme, host, credentials)
            }
        }

        pub(super) async fn rv_peer(value: Value) -> (String, String, String, u64, bool) {
            let peer = rv__url_peer(value);
            (
                peer.p_authority,
                peer.p_target,
                peer.p_hostname,
                peer.p_port,
                peer.p_tls,
            )
        }

        pub(super) async fn rv_with_query(value: Value, name: String, data: String) -> Value {
            let query = policy::rv__append_query(
                crate::url::rustv::rv__url_query(value.clone()),
                |i| byte(&name, i),
                |i| byte(&data, i),
            );
            crate::url::rustv::rv__url_queried(value, query)
        }

        pub(super) async fn rv_form_data(entries: RvList<(String, String)>) -> String {
            let fields = entries.as_slice();
            policy::rv__form_body(fields.len() as u64, |i, value, j| {
                let pair = &fields[i as usize];
                byte(if value { &pair.1 } else { &pair.0 }, j)
            })
        }

        pub(super) async fn rv_link_target(value: String, relation: String) -> Option<String> {
            policy::rv__link_target(|i| byte(&value, i), |i| byte(&relation, i))
        }

        pub(super) async fn rv_fields(stream: Stream) -> RvList<(String, String)> {
            stream.headers
        }

        pub(super) async fn rv_read_lossy(data: Arc<[u8]>) -> String {
            String::from_utf8_lossy(&data).into_owned()
        }

        pub(super) async fn rv_retry_delay(
            status: u64,
            all: bool,
            delay: u64,
            now: Option<u64>,
            after: Option<String>,
            remaining: Option<String>,
            reset: Option<String>,
        ) -> Option<u64> {
            policy::rv__retry_delay(status, all, delay, now, after, remaining, reset)
        }

        pub(super) fn rv_open_request(
            client: Client,
            wire: Wire,
            maximum: u64,
        ) -> TaskFuture<Result<Stream, String>> {
            Box::pin(async move {
                let deadline = Instant::now()
                    .checked_add(client.timeout)
                    .ok_or("invalid HTTP timeout")?;
                let slot = timeout_at(deadline, client.slots.acquire_owned())
                    .await
                    .map_err(|_| super::super::TIMEOUT)?
                    .ok_or("HTTP client unavailable")?;
                super::super::open(client.transport, wire, maximum, deadline, Some(slot))
                    .await
                    .map_err(|e| e.0)
            })
        }

        pub(super) fn rv_start_get(
            wire: Wire,
            maximum: u64,
            timeout_ms: u64,
        ) -> TaskFuture<Result<Stream, (String, bool)>> {
            Box::pin(async move {
                let deadline = Instant::now()
                    .checked_add(Duration::from_millis(timeout_ms))
                    .ok_or_else(|| ("request timeout is too large".into(), false))?;
                super::super::open(Pool::shared(), wire, maximum, deadline, None).await
            })
        }
    }

    include!(concat!(env!("RUSTV_CORE_DIR"), "/http_client.rs"));
}

pub use requests::{
    rv_bytes_body, rv_form_body, rv_get, rv_get_public_bytes, rv_get_retry, rv_get_retry_all,
    rv_get_text, rv_header, rv_header_values, rv_json_body, rv_link, rv_open, rv_query,
    rv_read_json, rv_request, rv_send, rv_set_header, rv_stream_header, rv_text_body,
};
pub type Call = requests::rv_Call;
pub type Response = requests::rv_Response;
use requests::rv__Wire;

struct Download {
    response: Incoming,
    deadline: Instant,
    remaining: u64,
    _slot: Option<Permit>,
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
    headers: RvList<(String, String)>,
    cursor: Arc<Mutex<Cursor>>,
    stop: Cancellation,
}

const TIMEOUT: &str = "HTTP request timed out";
const CLOSED: &str = "HTTP response closed";

async fn open(
    pool: Pool,
    wire: rv__Wire,
    maximum: u64,
    deadline: Instant,
    slot: Option<Permit>,
) -> Result<Stream, (String, bool)> {
    if Instant::now() >= deadline {
        return Err((TIMEOUT.to_owned(), true));
    }
    let response = timeout_at(deadline, Incoming::start(pool, wire))
        .await
        .map_err(|_| (TIMEOUT.to_owned(), true))??;
    // A retryable status can take precedence over a large declared body.
    // For a streaming call, reject the length before returning the cursor.
    let length = response.length;
    policy::rv__response_limit(slot.is_some(), length, maximum)
        .map_err(|error| (error, false))?;
    let status = response.head.p_status;
    let headers = response.head.p_fields.clone();
    let live = (!response.complete()).then_some(Download {
        response,
        deadline,
        remaining: maximum,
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
        if Instant::now() >= job.deadline {
            return Err(self.fail(TIMEOUT.into()));
        }
        let frame = until(stop, timeout_at(job.deadline, job.response.chunk(job.remaining))).await;
        let (bytes, remaining) = match frame {
            None => return Err(self.fail(CLOSED.into())),
            Some(Err(_)) => return Err(self.fail(TIMEOUT.into())),
            Some(Ok(Err(e))) => return Err(self.fail(e)),
            Some(Ok(Ok(None))) => {
                self.live = None;
                return Ok(false);
            }
            Some(Ok(Ok(Some(chunk)))) => chunk,
        };
        if self.buffered.try_reserve(bytes.len()).is_err() {
            return Err(self.fail("response too large for memory".into()));
        }
        self.buffered.extend_from_slice(&bytes);
        match remaining {
            Some(left) => job.remaining = left,
            None => self.live = None,
        }
        Ok(true)
    }
}

use requests::{rv__ChunkStep as ChunkStep, rv__Release as Release};
use rustv_std::RvAction;

struct Chunks<'a> {
    stream: &'a Stream,
    cursor: Option<MutexGuard<'a, Cursor>>,
}

impl RvAction<(ChunkStep,), Result<u64, String>> for Chunks<'_> {
    async fn rv_invoke(&mut self, (step,): (ChunkStep,)) -> Result<u64, String> {
        match step {
            ChunkStep::v_Inspect => self.cursor = Some(self.stream.cursor.lock().await),
            ChunkStep::v_Pull => {
                self.cursor.as_mut().expect("locked cursor").pull(&self.stream.stop).await?;
            }
        }
        let cursor = self.cursor.as_ref().expect("locked cursor");
        Ok((cursor.buffered.len() - cursor.start) as u64)
    }
}

pub fn rv_read_chunk(
    stream: Stream,
    maximum: u64,
) -> TaskFuture<Result<Option<Arc<[u8]>>, String>> {
    Box::pin(async move {
        let mut read = Chunks { stream: &stream, cursor: None };
        let Some((size, drained)) = requests::rv_read_chunk(maximum, &mut read).await? else {
            return Ok(None);
        };
        let mut cursor = read.cursor.expect("locked cursor");
        let end = cursor.start + size as usize;
        let data = Arc::from(&cursor.buffered[cursor.start..end]);
        if drained {
            cursor.buffered.clear();
            cursor.start = 0;
        } else {
            cursor.start = end;
        }
        Ok(Some(data))
    })
}

struct Body<'a, T> {
    cursor: MutexGuard<'a, Cursor>,
    stop: &'a Cancellation,
    finish: fn(Vec<u8>) -> Result<T, String>,
}

impl<T> RvAction<(bool,), Result<Option<T>, String>> for Body<'_, T> {
    async fn rv_invoke(&mut self, (compact,): (bool,)) -> Result<Option<T>, String> {
        if compact {
            let start = std::mem::take(&mut self.cursor.start);
            self.cursor.buffered.drain(..start);
        }
        if self.cursor.pull(self.stop).await? {
            return Ok(None);
        }
        (self.finish)(std::mem::take(&mut self.cursor.buffered)).map(Some)
    }
}

pub fn rv_read_bytes(stream: Stream) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(async move {
        let mut body = Body {
            cursor: stream.cursor.lock().await,
            stop: &stream.stop,
            finish: |data| Ok(Arc::from(data)),
        };
        requests::rv_read_bytes(&mut body).await
    })
}

pub fn rv_read_text(stream: Stream) -> TaskFuture<Result<String, String>> {
    Box::pin(async move {
        let mut body = Body {
            cursor: stream.cursor.lock().await,
            stop: &stream.stop,
            finish: |data| String::from_utf8(data).map_err(|e| e.to_string()),
        };
        requests::rv_read_text(&mut body).await
    })
}

impl RvAction<(Release,), ()> for Stream {
    async fn rv_invoke(&mut self, (step,): (Release,)) {
        match step {
            Release::v_Wake => { rv_cancel(self.stop.clone()).await; }
            Release::v_Discard(reason) => {
                self.cursor.lock().await.fail(reason);
            }
        }
    }
}

pub fn rv_close(stream: Stream) -> TaskFuture<()> {
    Box::pin(async move {
        let mut stream = stream;
        requests::rv_close(&mut stream).await
    })
}

#[cfg(test)]
mod tests {
    use rustv_std::{block_on, RvList};
    fn retry(status: u64, headers: &[(&str, &str)], all: bool) -> Option<u64> {
        let fields = RvList::new(
            headers
                .iter()
                .map(|&(key, value)| (key.to_owned(), value.to_owned()))
                .collect(),
        );
        block_on(super::requests::rv__retry(
            status,
            fields,
            all,
            2,
            Some(784111687),
        ))
    }

    #[test]
    fn retry_waits_at_a_fixed_clock() {
        for (value, expected) in [
            ("90", 90),
            ("90xyz", 90),
            ("21601", 21600),
            ("9223372036854775808", 2),
            ("Sun, 06 Nov 1994 08:49:37 GMT", 90),
            ("Sunday, 06-Nov-94 08:49:37 GMT", 90),
            ("Sun Nov  6 08:49:37 1994", 90),
            ("Sun, 06 Nov 1994 08:46:37 GMT", 2),
            ("0", 2),
            ("1", 2),
            ("bad", 2),
            ("-1", 2),
            ("18446744073709551616", 2),
        ] {
            let headers = [("retry-after", value)];
            assert_eq!(retry(429, &headers, true), Some(expected), "{value}");
            assert_eq!(retry(403, &headers, true), Some(2));
            assert_eq!(retry(302, &headers, true), None);
        }
        let mut headers = vec![
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset", "784111697"),
        ];
        assert_eq!(retry(403, &headers, false), Some(10));
        headers.push(("retry-after", "31"));
        assert_eq!(retry(429, &headers, false), None);
        headers.push(("retry-after", " 12extra "));
        assert_eq!(retry(429, &headers, false), None);
        assert_eq!(retry(429, &headers, true), Some(12));
        headers.truncate(2);
        headers.push(("retry-after", "�"));
        assert_eq!(retry(429, &headers, false), None);
        assert_eq!(retry(429, &headers, true), Some(2));
    }
}
