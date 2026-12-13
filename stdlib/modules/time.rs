pub use rustv_std::rv_sleep;
#[allow(unused)]
mod clock {
    use super::{rv_format_rfc3339, rv_unix_ms};
    use rustv_std::RvPropagate;
    include!(env!("RUSTV_TIME_RS"));
}
pub use clock::rv_now_rfc3339;

pub async fn rv_format_utc(seconds: u64, nanos: u64) -> Result<String, String> {
    if nanos >= 1_000_000_000 {
        return Err("expected nanoseconds below one second".into());
    }
    let instant = i64::try_from(seconds)
        .ok()
        .and_then(|s| chrono::DateTime::from_timestamp(s, nanos as u32))
        .filter(|time| chrono::Datelike::year(time) <= 9999)
        .ok_or("time outside RFC 3339 year range")?;
    Ok(instant.to_rfc3339())
}

pub async fn rv_format_rfc3339(unix_ms: u64) -> Result<String, String> {
    let instant = i64::try_from(unix_ms)
        .ok()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .filter(|time| chrono::Datelike::year(time) <= 9999)
        .ok_or("time outside RFC 3339 year range")?;
    Ok(instant.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

pub async fn rv_parse_rfc3339(text: String) -> Result<u64, String> {
    let instant = chrono::DateTime::parse_from_rfc3339(&text).map_err(|e| e.to_string())?;
    if instant.timestamp_subsec_nanos() >= 1_000_000_000 {
        return Err("Unix milliseconds cannot represent a leap second".into());
    }
    let ms = instant.timestamp_millis();
    if chrono::Datelike::year(&instant.to_utc()) > 9999 {
        return Err("time outside RFC 3339 year range".into());
    }
    u64::try_from(ms).map_err(|_| "time precedes Unix epoch".into())
}

pub async fn rv_monotonic_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}
pub async fn rv_unix_nanos_le() -> std::sync::Arc<[u8]> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::sync::Arc::from(nanos.to_le_bytes().as_slice())
}
pub async fn rv_unix_ms() -> Result<u64, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis()
        .try_into()
        .map_err(|_| "timestamp overflow".into())
}
