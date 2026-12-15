use super::TaskFuture;
#[path = "http_client.rs"]
mod outbound;
pub use outbound::*;
#[path = "http_server.rs"]
mod server;
pub use server::*;
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
pub fn rv_get_text(url: String) -> TaskFuture<Result<String, String>> {
    Box::pin(async move {
        static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
        async {
            CLIENT
                .get_or_init(reqwest::Client::new)
                .get(url)
                .send()
                .await?
                .error_for_status()?
                .text()
                .await
        }
        .await
        .map_err(|e: reqwest::Error| e.to_string())
    })
}

#[derive(Clone)]
pub struct Response {
    pub p_status: u64,
    pub p_body: String,
    headers: reqwest::header::HeaderMap,
}

struct RequestPolicy {
    retries: u64,
    delay_seconds: u64,
    timeout_seconds: u64,
    all_errors: bool,
}

const SINGLE_GET: RequestPolicy = RequestPolicy {
    retries: 0,
    delay_seconds: 2,
    timeout_seconds: 60,
    all_errors: false,
};

fn client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(15))
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

enum BodyError {
    Transport(reqwest::Error),
    TooLarge,
}

impl std::fmt::Display for BodyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport(error) => error.fmt(formatter),
            Self::TooLarge => formatter.write_str("response exceeds byte limit"),
        }
    }
}

async fn body_bytes(mut response: reqwest::Response, limit: u64) -> Result<Vec<u8>, BodyError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(BodyError::Transport)? {
        if (bytes.len() as u64).saturating_add(chunk.len() as u64) > limit {
            return Err(BodyError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn public_url(url: &reqwest::Url, https_only: bool) -> Result<(), String> {
    if !(url.scheme() == "https" || url.scheme() == "http" && !https_only)
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(
            "public GET requires an anonymous HTTP(S) URL within the allowed protocols".into(),
        );
    }
    Ok(())
}

pub fn rv_get_public_bytes(
    address: String,
    accept: String,
    limit: u64,
    timeout_ms: u64,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(async move {
        let mut url = reqwest::Url::parse(&address).map_err(|e| e.to_string())?;
        let https_only = url.scheme() == "https";
        let deadline = tokio::time::Instant::now()
            .checked_add(Duration::from_millis(timeout_ms))
            .ok_or("request timeout is too large")?;
        let client = client()?;
        // Each redirect gets a new anonymous request. The same deadline covers
        // all redirects and the final body, including a stalled final chunk.
        for redirects in 0..=50 {
            public_url(&url, https_only)?;
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err("public GET timed out".into());
            }
            let response = client
                .get(url.clone())
                .header(reqwest::header::ACCEPT, &accept)
                .timeout(remaining)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .error_for_status()
                .map_err(|e| e.to_string())?;
            if response.status().is_redirection() {
                if let Some(location) = response.headers().get(reqwest::header::LOCATION) {
                    if redirects == 50 {
                        return Err("public GET exceeded 50 redirects".into());
                    }
                    url = url
                        .join(location.to_str().map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                    continue;
                }
            }
            if response
                .content_length()
                .is_some_and(|length| length > limit)
            {
                return Err(BodyError::TooLarge.to_string());
            }
            return body_bytes(response, limit)
                .await
                .map(Arc::from)
                .map_err(|e| e.to_string());
        }
        unreachable!("the redirect limit is checked before following each redirect")
    })
}

pub fn rv_get(
    address: String,
    headers: rustv_std::RvMap<String, String>,
    limit: u64,
) -> TaskFuture<Result<Response, String>> {
    get(address, headers, limit, SINGLE_GET)
}
pub fn rv_get_retry(
    address: String,
    headers: rustv_std::RvMap<String, String>,
    limit: u64,
) -> TaskFuture<Result<Response, String>> {
    get(
        address,
        headers,
        limit,
        RequestPolicy {
            retries: 3,
            ..SINGLE_GET
        },
    )
}
pub fn rv_get_retry_all(
    address: String,
    headers: rustv_std::RvMap<String, String>,
    limit: u64,
    retries: u64,
    delay_seconds: u64,
    timeout_seconds: u64,
) -> TaskFuture<Result<Response, String>> {
    get(
        address,
        headers,
        limit,
        RequestPolicy {
            retries,
            delay_seconds,
            timeout_seconds,
            all_errors: true,
        },
    )
}

fn retry_after_seconds(value: &str, now: SystemTime) -> Option<u64> {
    let value = value.trim_matches([' ', '\t']);
    if let Ok(deadline) = httpdate::parse_http_date(value) {
        let at = deadline.duration_since(UNIX_EPOCH).ok()?.as_secs();
        let current = now.duration_since(UNIX_EPOCH).ok()?.as_secs();
        return Some(at.saturating_sub(current));
    }
    let end = value.bytes().take_while(u8::is_ascii_digit).count();
    value[..end].parse::<i64>().ok().map(|n| n as u64)
}

fn retry_delay(
    status: u16,
    headers: &reqwest::header::HeaderMap,
    policy: &RequestPolicy,
    now: SystemTime,
) -> Option<Duration> {
    let transient = matches!(status, 408 | 429 | 500 | 502 | 503 | 504);
    if policy.all_errors {
        if status < 400 {
            return None;
        }
        let mut seconds = policy.delay_seconds;
        if transient {
            if let Some(after) = headers
                .get_all("retry-after")
                .iter()
                .last()
                .and_then(|h| h.to_str().ok())
                .and_then(|v| retry_after_seconds(v, now))
            {
                // libcurl caps a server-supplied delay at six hours.
                seconds = seconds.max(after.min(6 * 60 * 60));
            }
        }
        return Some(Duration::from_secs(seconds));
    }
    let remaining = headers
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok());
    let limited = status == 403 && remaining == Some("0");
    if !limited && !transient {
        return None;
    }
    let seconds = if let Some(after) = headers.get("retry-after") {
        // This bounded policy keeps the published numeric-only behavior.
        after.to_str().ok()?.parse::<u64>().ok()?
    } else if let Some(reset) = headers.get("x-ratelimit-reset").filter(|_| limited) {
        let at = reset.to_str().ok()?.parse::<u64>().ok()?;
        let now = now.duration_since(UNIX_EPOCH).ok()?.as_secs();
        at.saturating_sub(now)
    } else {
        policy.delay_seconds
    };
    (seconds <= 30).then(|| Duration::from_secs(seconds))
}
fn get(
    address: String,
    headers: rustv_std::RvMap<String, String>,
    limit: u64,
    policy: RequestPolicy,
) -> TaskFuture<Result<Response, String>> {
    Box::pin(async move {
        let client = client()?;
        let timeout = Duration::from_secs(policy.timeout_seconds);
        if std::time::Instant::now().checked_add(timeout).is_none() {
            return Err("request timeout is too large".into());
        }
        let mut req = client.get(address).timeout(timeout);
        for (key, value) in headers.entries() {
            req = req.header(key, value);
        }
        let req = req.build().map_err(|e| e.to_string())?;
        let mut left = policy.retries;
        let delay = Duration::from_secs(policy.delay_seconds);
        loop {
            let next = req.try_clone().ok_or("cannot replay GET request")?;
            let res = match client.execute(next).await {
                Ok(response) => response,
                Err(e) if left > 0 && (policy.all_errors || e.is_timeout() || e.is_connect()) => {
                    left -= 1;
                    tokio::time::sleep(delay).await;
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            };
            if left > 0 {
                if let Some(delay) = retry_delay(
                    res.status().as_u16(),
                    res.headers(),
                    &policy,
                    SystemTime::now(),
                ) {
                    drop(res);
                    left -= 1;
                    tokio::time::sleep(delay).await;
                    continue;
                }
            }
            let mut response = Response {
                p_status: res.status().as_u16().into(),
                p_body: String::new(),
                headers: res.headers().clone(),
            };
            // In all-errors mode the status itself is the failed attempt. A
            // slow, oversized or binary error page must not hide that status.
            if policy.all_errors && response.p_status >= 400 {
                return Ok(response);
            }
            let bytes = match body_bytes(res, limit).await {
                Ok(bytes) => bytes,
                Err(BodyError::Transport(e))
                    if left > 0 && (policy.all_errors || e.is_timeout() || e.is_body()) =>
                {
                    left -= 1;
                    tokio::time::sleep(delay).await;
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            };
            response.p_body = String::from_utf8(bytes).map_err(|e| e.to_string())?;
            return Ok(response);
        }
    })
}
pub async fn rv_header(response: Response, name: String) -> Option<String> {
    response.headers.get(name)?.to_str().ok().map(str::to_owned)
}
pub async fn rv_link(response: Response, relation: String) -> Option<String> {
    for value in response.headers.get_all("link") {
        let value = value.to_str().ok()?;
        let mut quoted = false;
        let mut bracket = false;
        let mut escape = false;
        for item in value.split(|c| {
            if escape {
                escape = false;
                return false;
            }
            match c {
                '\\' if quoted => escape = true,
                '"' if !bracket => quoted = !quoted,
                '<' if !quoted => bracket = true,
                '>' if !quoted => bracket = false,
                ',' if !quoted && !bracket => return true,
                _ => {}
            }
            false
        }) {
            if let Some((target, params)) = item
                .trim()
                .strip_prefix('<')
                .and_then(|s| s.split_once('>'))
            {
                if params
                    .split(';')
                    .filter_map(|param| param.trim().split_once('='))
                    .any(|(k, v)| {
                        k.trim().eq_ignore_ascii_case("rel")
                            && v.trim()
                                .trim_matches('"')
                                .split_ascii_whitespace()
                                .any(|rel| rel.eq_ignore_ascii_case(&relation))
                    })
                {
                    return Some(target.into());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderMap, HeaderValue};

    #[test]
    fn retry_waits_at_a_fixed_clock() {
        let now = UNIX_EPOCH + Duration::from_secs(784111687);
        let policy = RequestPolicy {
            all_errors: true,
            ..SINGLE_GET
        };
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
            let mut headers = HeaderMap::new();
            headers.insert("retry-after", HeaderValue::from_static(value));
            assert_eq!(
                retry_delay(429, &headers, &policy, now),
                Some(Duration::from_secs(expected)),
                "{value}"
            );
            assert_eq!(
                retry_delay(403, &headers, &policy, now),
                Some(Duration::from_secs(2))
            );
            assert_eq!(retry_delay(302, &headers, &policy, now), None);
        }
        let mut headers = HeaderMap::new();
        headers.insert("x-ratelimit-remaining", HeaderValue::from_static("0"));
        headers.insert("x-ratelimit-reset", HeaderValue::from_static("784111697"));
        assert_eq!(
            retry_delay(403, &headers, &SINGLE_GET, now),
            Some(Duration::from_secs(10))
        );
        headers.insert("retry-after", HeaderValue::from_static("31"));
        assert_eq!(retry_delay(429, &headers, &SINGLE_GET, now), None);
    }
}
