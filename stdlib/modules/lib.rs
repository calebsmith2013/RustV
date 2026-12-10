//! RustV standard module implementations. The compiler imports only requested namespaces.
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{path::PathBuf, sync::Arc};

pub use serde;
#[path = "../output_file.rs"]
mod output_file;
pub mod toml;
pub mod math;
pub mod syntax;
mod path_pattern;
pub mod regex {
    use super::{Arc, RvList};

    pub type Pattern = Arc<::regex::Regex>;

    #[derive(Clone)]
    pub struct Match {
        pub p_text: String,
        pub p_start: u64,
        pub p_end: u64,
    }

    pub async fn rv_compile(pattern: String) -> Result<Pattern, String> {
        ::regex::Regex::new(&pattern)
            .map(Arc::new)
            .map_err(|e| e.to_string())
    }

    pub async fn rv_is_match(pattern: Pattern, text: String) -> bool {
        pattern.is_match(&text)
    }

    pub async fn rv_find(pattern: Pattern, text: String) -> Option<String> {
        pattern.find(&text).map(|m| m.as_str().to_owned())
    }

    pub async fn rv_find_all(pattern: Pattern, text: String) -> RvList<Match> {
        let matches = pattern.find_iter(&text).map(|m| Match {
            p_text: m.as_str().to_owned(),
            p_start: m.start() as u64,
            p_end: m.end() as u64,
        });
        RvList::new(matches.collect())
    }

    pub async fn rv_captures(pattern: Pattern, text: String) -> Option<RvList<Option<String>>> {
        let groups = pattern.captures(&text)?;
        let values = groups.iter().map(|m| m.map(|s| s.as_str().to_owned()));
        Some(RvList::new(values.collect()))
    }
}

mod json_snapshot;
pub mod json {
    pub use super::json_snapshot::{rv_read_zstd, rv_store_zstd};
    pub async fn rv_decode<T: serde::de::DeserializeOwned>(text: String) -> Result<T, String> {
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }
    pub async fn rv_encode_record<T: serde::Serialize>(value: T) -> Result<String, String> {
        serde_json::to_string(&value).map_err(|e| e.to_string())
    }
    pub async fn rv_encode_record_pretty<T: serde::Serialize>(value: T) -> Result<String, String> {
        serde_json::to_string_pretty(&value).map_err(|err| err.to_string())
    }
    pub async fn rv_encode_pretty<T: serde::Serialize>(value: T) -> Result<String, String> {
        let mut json = serde_json::to_value(value).map_err(|e| e.to_string())?;
        json.sort_all_objects();
        serde_json::to_string_pretty(&json).map_err(|e| e.to_string())
    }
    pub type Value = serde_json::Value;
    pub async fn rv_value<T: serde::Serialize>(value: T) -> Result<Value, String> {
        serde_json::to_value(value).map_err(|error| error.to_string())
    }
    pub async fn rv_real(value: Value) -> Option<f64> { value.as_f64() }
    pub async fn rv_fixed(value: Value, places: u64) -> Result<String, String> {
        let n = value.as_f64().ok_or("expected a JSON number")?;
        if places > 20 { return Err("decimal precision exceeds 20".into()); }
        Ok(format!("{n:.precision$}", precision = places as usize))
    }
    pub async fn rv_number_between(value: Value, minimum: Value, maximum: Value) -> bool {
        matches!((value.as_f64(), minimum.as_f64(), maximum.as_f64()),
            (Some(n), Some(min), Some(max)) if n >= min && n <= max)
    }
    pub async fn rv_raw_array(text: String) -> Result<super::RvList<String>, String> {
        let items: Vec<Box<serde_json::value::RawValue>> =
            serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(super::RvList::new(
            items.into_iter().map(|raw| raw.get().to_owned()).collect(),
        ))
    }
    pub async fn rv_raw_field(text: String, key: String) -> Result<String, String> {
        let mut fields: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>> =
            serde_json::from_str(&text).map_err(|e| e.to_string())?;
        fields
            .remove(&key)
            .map(|value| value.get().to_owned())
            .ok_or_else(|| format!("missing JSON field {key}"))
    }
    pub async fn rv_parse_bytes(bytes: super::Arc<[u8]>) -> Result<Value, String> {
        serde_json::from_slice(&bytes).map_err(|e|e.to_string())
    }
    pub async fn rv_parse(text: String) -> Result<Value, String> {
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }
    pub async fn rv_encode(value: Value) -> String {
        value.to_string()
    }
    pub async fn rv_get(value: Value, key: String) -> Option<Value> {
        value.get(key).cloned()
    }
    pub async fn rv_pointer(value: Value, pointer: String) -> Option<Value> {
        value.pointer(&pointer).cloned()
    }
    pub async fn rv_keys(value: Value) -> Option<super::RvList<String>> {
        value.as_object().map(|fields| super::RvList::new(fields.keys().cloned().collect()))
    }
    pub async fn rv_with_field(mut object: Value, key: String, value: Value) -> Result<Value, String> {
        object.as_object_mut().ok_or("expected a JSON object")?.insert(key, value);
        Ok(object)
    }
    pub async fn rv_at(value: Value, index: u64) -> Option<Value> {
        value.get(usize::try_from(index).ok()?).cloned()
    }
    pub async fn rv_text(value: Value) -> Option<String> {
        value.as_str().map(str::to_owned)
    }
    pub async fn rv_array(value: Value) -> Result<super::RvList<Value>, String> {
        match value {
            Value::Array(items) => Ok(super::RvList::new(items)),
            _ => Err("expected a JSON array".into()),
        }
    }
    pub async fn rv_bool(value: Value) -> Option<bool> {
        value.as_bool()
    }
    pub async fn rv_is_null(value: Value) -> bool {
        value.is_null()
    }
    pub async fn rv_is_i64(value: Value) -> bool {
        value.is_i64()
    }
    pub async fn rv_redact_keys(
        mut value: Value,
        fragments: super::RvList<String>,
        segments: super::RvList<String>,
    ) -> Value {
        fn redact(value: &mut Value, fragments: &[String], segments: &[String]) {
            match value {
                Value::Object(fields) => {
                    fields.retain(|name, _| {
                        let name = name.to_ascii_lowercase();
                        !fragments.iter().any(|word| name.contains(word))
                            && !name
                                .split(|c: char| !c.is_ascii_alphanumeric())
                                .any(|part| segments.iter().any(|word| word == part))
                    });
                    for child in fields.values_mut() {
                        redact(child, fragments, segments);
                    }
                }
                Value::Array(items) => {
                    for item in items {
                        redact(item, fragments, segments);
                    }
                }
                _ => {}
            }
        }
        redact(
            &mut value,
            &fragments.elements().collect::<Vec<_>>(),
            &segments.elements().collect::<Vec<_>>(),
        );
        value
    }
    pub async fn rv_int(value: Value) -> Option<u64> {
        value.as_u64()
    }
}
pub mod url {
    pub type Value = ::url::Url;
    /// Decode a URI component, preserving literal plus signs and requiring valid escapes.
    pub async fn rv_decode_segment(segment: String) -> Result<String, String> {
        let mut bytes = segment.bytes();
        let mut decoded = Vec::with_capacity(segment.len());
        while let Some(byte) = bytes.next() {
            if byte == b'%' {
                let mut digit = || bytes.next().and_then(|b| char::from(b).to_digit(16)).ok_or("invalid percent-encoding");
                decoded.push(((digit()? << 4) | digit()?) as u8);
            } else {
                decoded.push(byte);
            }
        }
        String::from_utf8(decoded).map_err(|_| "URI component is not valid UTF-8".into())
    }
    pub async fn rv_parse(text: String) -> Result<Value, String> {
        Value::parse(&text).map_err(|e| e.to_string())
    }
    pub async fn rv_resolve(base: Value, path: String) -> Result<Value, String> {
        base.join(&path).map_err(|e| e.to_string())
    }
    pub async fn rv_segment(text: String) -> String {
        let mut result = String::new();
        use std::fmt::Write;
        for b in text.bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
                result.push(char::from(b))
            } else {
                let _ = write!(result, "%{b:02X}");
            }
        }
        result
    }
    pub async fn rv_scoped(
        base: String,
        current: String,
        target: String,
    ) -> Result<String, String> {
        let base = Value::parse(&base).map_err(|e| e.to_string())?;
        let current = Value::parse(&current).map_err(|e| e.to_string())?;
        let next = current.join(&target).map_err(|e| e.to_string())?;
        let prefix = base.path().trim_end_matches('/');
        let path = next.path().to_ascii_lowercase();
        if !matches!(base.scheme(), "http" | "https")
            || base.origin() != next.origin()
            || !next.username().is_empty()
            || next.password().is_some()
            || next.fragment().is_some()
            || ["%2f", "%5c", "%25"]
                .iter()
                .any(|encoded| path.contains(encoded))
            || !(next.path() == prefix
                || next
                    .path()
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('/')))
        {
            return Err("continuation leaves the configured API scope".into());
        }
        Ok(next.into())
    }
    pub async fn rv_host(value: Value) -> Option<String> {
        value.host_str().map(str::to_owned)
    }
    pub async fn rv_text(value: Value) -> String {
        value.into()
    }
}
pub mod http;
pub mod csv {
    pub type Reader = Arc<std::sync::Mutex<::csv::Reader<std::fs::File>>>;
    pub fn rv_open(path: PathBuf) -> TaskFuture<Result<Reader, String>> {
        Box::pin(async move { open_reader(path, false).await })
    }
    pub fn rv_open_flexible(path: PathBuf) -> TaskFuture<Result<Reader, String>> {
        Box::pin(async move { open_reader(path, true).await })
    }
    async fn open_reader(path: PathBuf, flexible: bool) -> Result<Reader, String> {
        worker(move || {
            ::csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(flexible)
                .from_path(path)
                .map(|r| Arc::new(std::sync::Mutex::new(r)))
                .map_err(|e| e.to_string())
        })
        .await
    }
    pub fn rv_next(reader: Reader) -> TaskFuture<Result<Option<RvList<String>>, String>> {
        Box::pin(async move {
            worker(move || {
                let mut row = ::csv::StringRecord::new();
                let found = reader
                    .lock()
                    .map_err(|_| "CSV reader unavailable")?
                    .read_record(&mut row)
                    .map_err(|e| e.to_string())?;
                Ok(found.then(|| RvList::new(row.iter().map(str::to_owned).collect())))
            })
            .await
        })
    }
    use super::*;
    #[allow(unused)]
    mod writer {
        use rustv_std::*;
        include!(env!("RUSTV_CSV_RS"));
    }
    pub use writer::rv_row;
    pub fn rv_parse(input: String) -> TaskFuture<Result<RvList<RvList<String>>, String>> {
        Box::pin(async move {
            let mut rows = Vec::new();
            for row in ::csv::ReaderBuilder::new()
                .has_headers(false)
                .from_reader(input.as_bytes())
                .records()
            {
                rows.push(RvList::new(
                    row.map_err(|e| e.to_string())?
                        .iter()
                        .map(str::to_owned)
                        .collect(),
                ));
            }
            Ok(RvList::new(rows))
        })
    }
}
pub mod glob {
    pub use super::path_pattern::rv_matches_segments;
    pub type Paths = Arc<std::sync::Mutex<::glob::Paths>>;
    pub fn rv_open(pattern: String) -> TaskFuture<Result<Paths, String>> {
        Box::pin(async move {
            worker(move || {
                ::glob::glob(&pattern)
                    .map(|p| Arc::new(std::sync::Mutex::new(p)))
                    .map_err(|e| e.to_string())
            })
            .await
        })
    }
    pub fn rv_next(paths: Paths) -> TaskFuture<Result<Option<PathBuf>, String>> {
        Box::pin(async move {
            worker(move || {
                paths
                    .lock()
                    .map_err(|_| "glob iterator unavailable")?
                    .next()
                    .transpose()
                    .map_err(|e| e.to_string())
            })
            .await
        })
    }
    use super::*;
    #[allow(unused)]
    mod collect {
        use super::{rv_next, rv_open};
        use rustv_std::*;
        include!(env!("RUSTV_GLOB_RS"));
    }
    pub use collect::rv_paths;
}
pub mod xml {
    use super::RvList;
    use super::TaskFuture;
    use quick_xml::{events::Event, Reader};
    pub type Stream = std::sync::Arc<std::sync::Mutex<Reader<std::io::BufReader<std::fs::File>>>>;
    #[derive(Clone)]
    pub struct Item {
        pub p_kind: String,
        pub p_value: String,
    }
    pub fn rv_open(path: std::path::PathBuf) -> TaskFuture<Result<Stream, String>> {
        Box::pin(async move {
            super::worker(move || {
                Reader::from_file(path)
                    .map(|r| std::sync::Arc::new(std::sync::Mutex::new(r)))
                    .map_err(|e| e.to_string())
            })
            .await
        })
    }
    pub fn rv_next(stream: Stream) -> TaskFuture<Result<Option<Item>, String>> {
        Box::pin(async move {
            super::worker(move || {
                let mut reader = stream.lock().map_err(|_| "XML reader unavailable")?;
                let mut buffer = Vec::new();
                loop {
                    let event = reader
                        .read_event_into(&mut buffer)
                        .map_err(|e| e.to_string())?;
                    let (kind, value) = match event {
                        Event::Start(e) => ("start", e.name().as_ref().to_vec()),
                        Event::End(e) => ("end", e.name().as_ref().to_vec()),
                        Event::Empty(e) => ("empty", e.name().as_ref().to_vec()),
                        Event::Text(e) => ("text", e.into_inner().into_owned()),
                        Event::CData(e) => ("cdata", e.into_inner().into_owned()),
                        Event::GeneralRef(e) => ("reference", e.into_inner().into_owned()),
                        Event::Eof => return Ok(None),
                        _ => {
                            buffer.clear();
                            continue;
                        }
                    };
                    return Ok(Some(Item {
                        p_kind: kind.into(),
                        p_value: String::from_utf8(value).map_err(|e| e.to_string())?,
                    }));
                }
            })
            .await
        })
    }
    pub fn rv_elements(input: String) -> TaskFuture<Result<RvList<String>, String>> {
        Box::pin(async move {
            let mut reader = Reader::from_str(&input);
            let mut names = Vec::new();
            loop {
                match reader.read_event().map_err(|e| e.to_string())? {
                    Event::Start(e) | Event::Empty(e) => names.push(
                        std::str::from_utf8(e.name().as_ref())
                            .map_err(|e| e.to_string())?
                            .into(),
                    ),
                    Event::Eof => return Ok(RvList::new(names)),
                    _ => {}
                }
            }
        })
    }
}
pub mod wav {
    pub fn rv_read_pcm16(path: PathBuf) -> TaskFuture<Result<RvList<f32>, String>> {
        Box::pin(async move {
            worker(move || {
                let mut reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
                if reader.spec().bits_per_sample != 16
                    || reader.spec().sample_format != hound::SampleFormat::Int
                {
                    return Err("expected 16-bit PCM WAV".into());
                }
                reader
                    .samples::<i16>()
                    .map(|s| s.map(|v| f32::from(v) / 32768.0))
                    .collect::<Result<Vec<_>, _>>()
                    .map(RvList::new)
                    .map_err(|e| e.to_string())
            })
            .await
        })
    }
    pub fn rv_encode_pcm16(
        rate: u64,
        channels: u64,
        samples: RvList<f32>,
    ) -> TaskFuture<Result<Arc<[u8]>, String>> {
        Box::pin(async move {
            worker(move || {
                let channels = u16::try_from(channels).map_err(|_| "invalid channel count")?;
                let rate = u32::try_from(rate).map_err(|_| "invalid sample rate")?;
                if channels == 0
                    || channels > u16::MAX / 2
                    || rate == 0
                    || rate.checked_mul(u32::from(channels) * 2).is_none()
                    || samples.len() % usize::from(channels) != 0
                    || samples.len() > (u32::MAX as usize - 64) / 2
                {
                    return Err("invalid PCM dimensions".into());
                }
                let mut bytes = std::io::Cursor::new(Vec::new());
                let spec = hound::WavSpec {
                    channels,
                    sample_rate: rate,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                };
                let mut writer =
                    hound::WavWriter::new(&mut bytes, spec).map_err(|e| e.to_string())?;
                for sample in samples.elements() {
                    writer
                        .write_sample((sample * 32768.0).round() as i16)
                        .map_err(|e| e.to_string())?;
                }
                writer.finalize().map_err(|e| e.to_string())?;
                Ok(Arc::from(bytes.into_inner()))
            })
            .await
        })
    }
    use super::*;
    #[derive(Clone, Copy)]
    pub struct Info {
        pub p_channels: u64,
        pub p_rate: u64,
        pub p_frames: u64,
        pub p_bits: u64,
    }
    pub fn rv_info(path: PathBuf) -> TaskFuture<Result<Info, String>> {
        Box::pin(async move {
            worker(move || {
                let reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
                let spec = reader.spec();
                Ok(Info {
                    p_channels: spec.channels.into(),
                    p_rate: spec.sample_rate.into(),
                    p_frames: reader.duration().into(),
                    p_bits: spec.bits_per_sample.into(),
                })
            })
            .await
        })
    }
}
pub mod encoding {
    use super::*;
    use ::base64::{engine::general_purpose::STANDARD, Engine};
    pub async fn rv_base64(bytes: Arc<[u8]>) -> String {
        STANDARD.encode(bytes)
    }
    pub async fn rv_decode64(text: String) -> Result<Arc<[u8]>, String> {
        STANDARD
            .decode(text)
            .map(Arc::from)
            .map_err(|e| e.to_string())
    }
    pub async fn rv_bytes(text: String) -> Arc<[u8]> {
        Arc::from(text.into_bytes())
    }
    pub async fn rv_text(bytes: Arc<[u8]>) -> Result<String, String> {
        String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())
    }
    pub async fn rv_unhex(value: String) -> Result<Arc<[u8]>, String> {
        if !value.len().is_multiple_of(2) {
            return Err("hex value had odd length".into());
        }
        let nibble = |byte| char::from(byte).to_digit(16).ok_or_else(|| "invalid hex digit".to_owned());
        value.as_bytes().chunks_exact(2).map(|pair| {
            Ok(((nibble(pair[0])? << 4) | nibble(pair[1])?) as u8)
        }).collect::<Result<Vec<_>, _>>().map(Arc::from)
    }
    /// Open an AES-GCM message whose 16-byte authentication tag follows its ciphertext.
    pub fn rv_open_aes256_gcm(
        key: Arc<[u8]>, nonce: Arc<[u8]>, sealed: Arc<[u8]>, associated: Arc<[u8]>,
    ) -> TaskFuture<Result<Arc<[u8]>, String>> {
        Box::pin(worker(move || {
            if key.len() != 32 || nonce.len() != 12 || sealed.len() < 16 {
                return Err("invalid AES-256-GCM key, nonce or tag length".into());
            }
            let (ciphertext, tag) = sealed.split_at(sealed.len() - 16);
            openssl::symm::decrypt_aead(openssl::symm::Cipher::aes_256_gcm(), &key, Some(&nonce), &associated, ciphertext, tag)
                .map(Arc::from).map_err(|_| "AES-256-GCM authentication failed".into())
        }))
    }
    pub async fn rv_sha1(bytes: Arc<[u8]>) -> String {
        use sha1::Digest;
        format!("{:x}", sha1::Sha1::digest(bytes))
    }
    pub async fn rv_sha1_parts(parts: super::RvList<Arc<[u8]>>) -> String {
        use sha1::{Digest, Sha1};
        let mut digest = Sha1::new();
        for part in parts.elements() { digest.update(part); }
        format!("{:x}", digest.finalize())
    }
    pub async fn rv_u64_le(value: u64) -> Arc<[u8]> {
        Arc::from(value.to_le_bytes())
    }
    /// First two digest bytes in network order, reduced to a caller-selected dimension.
    pub async fn rv_sha1_bucket(value: String, dimensions: u64) -> u64 {
        use sha1::Digest;
        let hash = sha1::Sha1::digest(value.as_bytes());
        u64::from(u16::from_be_bytes([hash[0], hash[1]])).checked_rem(dimensions).unwrap_or(0)
    }
    pub async fn rv_sha256(bytes: Arc<[u8]>) -> String {
        use sha2::Digest;
        format!("{:x}", sha2::Sha256::digest(bytes))
    }
}
pub mod time {
    pub use rustv_std::rv_sleep;
    #[allow(unused)]
    mod clock {
        use super::{rv_format_rfc3339, rv_unix_ms};
        include!(env!("RUSTV_TIME_RS"));
    }
    pub use clock::rv_now_rfc3339;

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
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default().as_nanos();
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
}
pub mod random {
    pub async fn rv_int() -> u64 {
        rand::random()
    }
}
pub mod log {
    async fn write(level: &str, message: String) {
        let task = tokio::task::try_id().map_or_else(|| "main".into(), |id| id.to_string());
        rustv_std::rv_stderr(format!("{level} [task={task}] {message}")).await;
    }
    pub async fn rv_info(message: String) {
        write("INFO", message).await;
    }
    pub async fn rv_error(message: String) {
        write("ERROR", message).await;
    }
    pub async fn rv_warn(message: String) {
        write("WARN", message).await;
    }
    pub async fn rv_debug(message: String) {
        write("DEBUG", message).await;
    }
}
mod task_cache;
pub mod task {
    pub use super::task_cache::*;
    use super::*;
    use tokio::sync::mpsc;

    pub type Signals = Arc<std::sync::Mutex<std::collections::BTreeSet<String>>>;
    pub async fn rv_signals() -> Signals {
        Signals::default()
    }
    pub async fn rv_mark(signals: Signals, key: String) {
        signals.lock().unwrap().insert(key);
    }
    pub async fn rv_marked(signals: Signals, key: String) -> bool {
        signals.lock().unwrap().contains(&key)
    }
    pub async fn rv_take_mark(signals: Signals, key: String) -> bool {
        signals.lock().unwrap().remove(&key)
    }

    pub struct TaskSet<T> {
        tasks: std::sync::Mutex<tokio::task::JoinSet<T>>,
        consumer: tokio::sync::Mutex<()>,
    }
    pub type Group<T> = Arc<TaskSet<T>>;

    pub async fn rv_group<T>() -> Group<T> {
        Arc::new(TaskSet {
            tasks: std::sync::Mutex::new(tokio::task::JoinSet::new()),
            consumer: tokio::sync::Mutex::new(()),
        })
    }
    pub async fn rv_submit<T, U, F, Fut>(group: Group<U>, value: T, function: F)
    where
        U: Send + 'static,
        F: FnOnce(T) -> Fut,
        Fut: std::future::Future<Output = U> + Send + 'static,
    {
        let job = function(value);
        group.tasks.lock().unwrap().spawn(job);
    }
    pub async fn rv_next<T: 'static>(group: Group<T>) -> Result<Option<T>, String> {
        // A JoinSet stores one consumer waker. Serialize receives, but release
        // the task-set lock between polls so other tasks can submit more work.
        let _consumer = group.consumer.lock().await;
        std::future::poll_fn(|cx| group.tasks.lock().unwrap().poll_join_next(cx))
            .await
            .transpose()
            .map_err(|err| err.to_string())
    }
    pub async fn rv_next_timeout<T: 'static>(
        group: Group<T>,
        milliseconds: u64,
    ) -> Result<Option<Option<T>>, String> {
        // poll_join_next leaves the pending job in the set on timeout.
        tokio::time::timeout(std::time::Duration::from_millis(milliseconds), rv_next(group))
            .await
            .ok()
            .transpose()
    }
    /// Run at most one job per executor worker and preserve input order.
    pub async fn rv_parallel_map<T, U, F, Fut>(values: RvList<T>, function: F) -> RvList<U>
    where
        T: Clone + Send + Sync + 'static,
        U: Send + 'static,
        F: Fn(T) -> Fut + Copy,
        Fut: std::future::Future<Output = U> + Send + 'static,
    {
        let limit = tokio::runtime::Handle::current()
            .metrics()
            .num_workers()
            .max(1);
        let mut pending = std::collections::VecDeque::new();
        let mut result = Vec::with_capacity(values.len());
        for value in values.elements() {
            pending.push_back(tokio::spawn(function(value)));
            if pending.len() == limit {
                result.push(
                    pending
                        .pop_front()
                        .unwrap()
                        .await
                        .expect("parallel task failed"),
                );
            }
        }
        for task in pending {
            result.push(task.await.expect("parallel task failed"));
        }
        RvList::from_vec(result)
    }
    pub type Sender = mpsc::Sender<String>;
    pub type Receiver = Arc<tokio::sync::Mutex<mpsc::Receiver<String>>>;
    #[derive(Clone)]
    pub struct Channel {
        pub p_sender: Sender,
        pub p_receiver: Receiver,
    }
    pub async fn rv_channel(capacity: u64) -> Result<Channel, String> {
        let n = usize::try_from(capacity).map_err(|_| "capacity too large")?;
        if n == 0 || n > tokio::sync::Semaphore::MAX_PERMITS {
            return Err("invalid channel capacity".into());
        }
        let (sender, receiver) = mpsc::channel(n);
        Ok(Channel {
            p_sender: sender,
            p_receiver: Arc::new(tokio::sync::Mutex::new(receiver)),
        })
    }
    pub async fn rv_send(sender: Sender, text: String) -> Result<(), String> {
        sender.send(text).await.map_err(|e| e.to_string())
    }
    pub async fn rv_receive_timeout(receiver: Receiver,milliseconds:u64)->Option<String> {
        tokio::time::timeout(std::time::Duration::from_millis(milliseconds),async {receiver.lock().await.recv().await}).await.ok().flatten()
    }
    pub async fn rv_receive(receiver: Receiver) -> Option<String> {
        receiver.lock().await.recv().await
    }
}

pub mod error {
    #[derive(Clone)]
    pub struct Error {
        message: String,
        cause: Option<std::sync::Arc<Error>>,
    }
    impl From<String> for Error {
        fn from(message: String) -> Self {
            Self {
                message,
                cause: None,
            }
        }
    }
    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.message)?;
            if let Some(cause) = &self.cause {
                write!(f, ": {cause}")?;
            }
            Ok(())
        }
    }
    pub async fn rv_report(error: Error) -> String {
        error.to_string()
    }
    pub async fn rv_new(message: String) -> Error {
        Error {
            message,
            cause: None,
        }
    }
    pub async fn rv_context(cause: Error, message: String) -> Error {
        Error {
            message,
            cause: Some(std::sync::Arc::new(cause)),
        }
    }
    pub async fn rv_cause(error: Error) -> Option<Error> {
        error.cause.as_deref().cloned()
    }
    pub async fn rv_message(error: Error) -> String {
        error.message
    }
}

pub mod text {
    pub async fn rv_lines(source: String) -> super::RvList<String> {
        super::RvList::new(source.lines().map(str::to_owned).collect())
    }
    pub async fn rv_debug_literal(value: String) -> String {
        format!("{value:?}")
    }
    #[derive(Clone)]
    pub struct SplitPair {
        pub p_first: String,
        pub p_second: String,
    }

    pub async fn rv_rsplit_once(value: String, separator: String) -> Option<SplitPair> {
        value.rsplit_once(&separator).map(|(first, second)| SplitPair {
            p_first: first.into(),
            p_second: second.into(),
        })
    }

    pub async fn rv_last_segment(value: String, separator: String) -> String {
        value.rsplit(&separator).next().unwrap_or_default().into()
    }

    pub async fn rv_has_control(value: String) -> bool { value.chars().any(char::is_control) }
    pub async fn rv_trim_end(value: String) -> String { value.trim_end().to_owned() }
    pub async fn rv_trim_ascii_identifier(value: String, extra: String) -> String {
        value.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && !extra.contains(ch)).to_owned()
    }
    /// Split Unicode words and camel-case identifiers, retaining acronym boundaries.
    pub async fn rv_identifier_words(value: String) -> super::RvList<String> {
        let mut words = Vec::new();
        let mut current = String::new();
        let mut chars = value.chars().peekable();
        let mut previous = None::<char>;
        while let Some(ch) = chars.next() {
            let boundary = ch.is_uppercase() && previous.is_some_and(|p| p.is_lowercase()
                || p.is_uppercase() && chars.peek().is_some_and(|next| next.is_lowercase()));
            if (!ch.is_alphanumeric() || boundary) && !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            if ch.is_alphanumeric() { current.extend(ch.to_lowercase()); }
            previous = Some(ch);
        }
        if !current.is_empty() { words.push(current); }
        super::RvList::new(words)
    }
    pub async fn rv_split_delimiters(value: String, delimiters: String) -> super::RvList<String> {
        let mut parts = Vec::new();
        let mut start = 0;
        for (i, ch) in value.char_indices() {
            if ch.is_whitespace() || delimiters.contains(ch) {
                if start != i { parts.push(value[start..i].to_owned()); }
                parts.push(ch.to_string());
                start = i + ch.len_utf8();
            }
        }
        if start != value.len() { parts.push(value[start..].to_owned()); }
        super::RvList::new(parts)
    }
    pub async fn rv_truncate_utf8(mut value: String, bytes: u64) -> String {
        if let Ok(mut end) = usize::try_from(bytes) {
            if end < value.len() {
                while !value.is_char_boundary(end) { end -= 1; }
                value.truncate(end);
            }
        }
        value
    }
    pub async fn rv_byte_len(value: String) -> u64 {
        value.len() as u64
    }

    /// Sliding windows of Unicode scalar values, capped before allocating the result.
    pub async fn rv_char_windows(value: String, width: u64, limit: u64) -> super::RvList<String> {
        let width = usize::try_from(width).unwrap_or(usize::MAX);
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        if width == 0 || width > value.len() { return super::RvList::new(Vec::new()); }
        let chars: Vec<char> = value.chars().take(width.saturating_add(limit.saturating_sub(1))).collect();
        super::RvList::new(chars.windows(width).take(limit).map(|w| w.iter().collect()).collect())
    }
    pub async fn rv_ascii_hex(value: String) -> bool {
        value.bytes().all(|b| b.is_ascii_hexdigit())
    }

    pub async fn rv_ascii_digits(value: String) -> bool {
        value.bytes().all(|b| b.is_ascii_digit())
    }

    pub async fn rv_contains_any(value: String, codepoints: super::RvList<u64>) -> bool {
        codepoints.elements().filter_map(|n| u32::try_from(n).ok().and_then(char::from_u32))
            .any(|c| value.contains(c))
    }
    pub async fn rv_ascii_lower(value: String) -> String {
        value.to_ascii_lowercase()
    }
    pub async fn rv_ends_with(value: String, suffix: String) -> bool {
        value.ends_with(&suffix)
    }
    pub async fn rv_starts_with(value: String, prefix: String) -> bool {
        value.starts_with(&prefix)
    }
    pub async fn rv_strip_extension(value: String) -> String {
        value
            .rsplit_once('.')
            .map_or(value.as_str(), |x| x.0)
            .into()
    }

    pub async fn rv_clean_lines(input: String, max_blank: u64) -> String {
        let normalized = input
            .replace("\r\n", "\n")
            .chars()
            .map(|c| match c {
                '\r' | '\x0c' => '\n',
                '\n' | '\t' => c,
                _ if c.is_control() => ' ',
                _ => c,
            })
            .collect::<String>();
        let mut result = String::with_capacity(normalized.len());
        let mut blank = 0;
        for line in normalized.lines() {
            let line = line.trim_end();
            if line.is_empty() {
                blank += 1;
                if blank > max_blank {
                    continue;
                }
            } else {
                blank = 0
            }
            result.push_str(line);
            result.push('\n');
        }
        result.trim().to_string()
    }
    pub async fn rv_nonspace_count(value: String) -> u64 {
        value.chars().filter(|c| !c.is_whitespace()).count() as u64
    }
    pub async fn rv_alnum_count(value: String) -> u64 {
        value.chars().filter(|c| c.is_alphanumeric()).count() as u64
    }
    pub async fn rv_split_once(
        value: String,
        separator: String,
    ) -> Result<super::RvList<String>, String> {
        value
            .split_once(&separator)
            .map(|(a, b)| super::RvList::new(vec![a.into(), b.into()]))
            .ok_or_else(|| format!("missing separator {separator:?}"))
    }
    pub async fn rv_strip_prefix(value: String, prefix: String) -> Option<String> {
        value.strip_prefix(&prefix).map(str::to_owned)
    }
    pub async fn rv_strip_suffix(value: String, suffix: String) -> Option<String> {
        value.strip_suffix(&suffix).map(str::to_owned)
    }
    pub async fn rv_parse_u64(value: String) -> Option<u64> {
        value.parse().ok()
    }
    pub async fn rv_strip_edges(
        value: String,
        prefix: String,
        suffix: String,
    ) -> Result<String, String> {
        value
            .strip_prefix(&prefix)
            .and_then(|s| s.strip_suffix(&suffix))
            .map(str::to_owned)
            .ok_or_else(|| "unexpected string boundaries".into())
    }
    pub async fn rv_portable_name(value: String) -> bool {
        !value.is_empty()
            && value != "."
            && value != ".."
            && value
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
    }
    pub async fn rv_trim_end_slashes(value: String) -> String {
        value.trim_end_matches('/').to_string()
    }
    pub async fn rv_trim(value: String) -> String {
        value.trim().into()
    }
    pub async fn rv_lower(value: String) -> String {
        value.to_lowercase()
    }
    pub async fn rv_alphanumeric(value: String) -> String {
        value.chars().filter(|c| c.is_alphanumeric()).collect()
    }
}

pub mod archive;
pub mod document;
pub mod git;
pub mod lfs;
pub mod io;
#[cfg(unix)]
mod local_socket;
#[cfg(not(unix))]
mod local_socket_unavailable;
pub mod process;

pub mod bytes;

mod scoped_fs;
mod watch;
pub mod fs {
    pub use super::watch::{Watcher, rv_watcher, rv_watch_paths, rv_watch_change};
    pub use super::scoped_fs::*;
    use super::*;
    pub fn rv_permissions(path: PathBuf) -> TaskFuture<Result<Option<u64>,String>> {
        Box::pin(worker(move || {
            #[cfg(unix)] {
                use std::os::unix::fs::PermissionsExt;
                return match std::fs::symlink_metadata(path) {
                    Ok(m) => Ok(Some(u64::from(m.permissions().mode() & 0o777))),
                    Err(e) if e.kind()==std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.to_string()),
                };
            }
            #[cfg(not(unix))] {let _=path; Ok(None)}
        }))
    }
    pub fn rv_remove_file(path: PathBuf) -> TaskFuture<Result<(), String>> {
        Box::pin(worker(move || std::fs::remove_file(path).map_err(|e|e.to_string())))
    }
    pub fn rv_canonical(path: PathBuf) -> TaskFuture<Result<PathBuf, String>> {
        Box::pin(worker(move || path.canonicalize().map_err(|e| e.to_string())))
    }

    pub fn rv_is_directory(path: PathBuf) -> TaskFuture<Result<bool, String>> {
        Box::pin(worker(move || Ok(std::fs::metadata(path).map_err(|e| e.to_string())?.is_dir())))
    }
    fn regular_reader(path: &std::path::Path) -> Result<std::fs::File, String> {
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(target_os = "linux")]
        {
            use rustix::fs::OFlags;
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
        }
        if !std::fs::symlink_metadata(path)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_file()
        {
            return Err("expected a regular file".into());
        }
        let file = options.open(path).map_err(|e| e.to_string())?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err("expected a regular file".into());
        }
        Ok(file)
    }
    pub fn rv_read_regular_bounded(
        path: PathBuf,
        maximum: u64,
    ) -> TaskFuture<Result<Arc<[u8]>, String>> {
        Box::pin(worker(move || {
            read_limited(regular_reader(&path)?, maximum)
        }))
    }
    pub fn rv_read_bounded(path: PathBuf, maximum: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
        Box::pin(worker(move || {
            read_limited(
                std::fs::File::open(path).map_err(|e| e.to_string())?,
                maximum,
            )
        }))
    }
    fn read_limited(file: std::fs::File, maximum: u64) -> Result<Arc<[u8]>, String> {
        use std::io::Read;
        let mut data = Vec::new();
        file.take(maximum.saturating_add(1))
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > maximum {
            return Err("file exceeds size limit".into());
        }
        Ok(Arc::from(data))
    }
    pub async fn rv_relative_to(path: PathBuf, base: PathBuf) -> Option<PathBuf> {
        path.strip_prefix(base).ok().map(std::path::Path::to_owned)
    }
    pub fn rv_link_kind(path: PathBuf) -> TaskFuture<Result<String, String>> {
        Box::pin(worker(move || match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.is_symlink() => Ok("link".into()),
            Ok(meta) if meta.is_dir() => Ok("directory".into()),
            Ok(meta) if meta.is_file() => Ok("file".into()),
            Ok(_) => Ok("other".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("missing".into()),
            Err(e) => Err(e.to_string()),
        }))
    }
    pub fn rv_child_directories(path: PathBuf) -> TaskFuture<Result<RvList<PathBuf>, String>> {
        Box::pin(worker(move || {
            let mut children = Vec::new();
            for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_type().map_err(|e| e.to_string())?.is_dir() { children.push(entry.path()); }
            }
            children.sort_unstable();
            Ok(RvList::new(children))
        }))
    }
    pub async fn rv_join(base: PathBuf, child: String) -> PathBuf {
        base.join(child)
    }
    pub async fn rv_display(path: PathBuf) -> String {
        path.display().to_string()
    }
    pub async fn rv_parent(path: PathBuf) -> Option<PathBuf> {
        path.parent().map(|p| p.to_path_buf())
    }
    pub async fn rv_file_name(path: PathBuf) -> Option<PathBuf> {
        path.file_name().map(PathBuf::from)
    }
    pub async fn rv_extension(path: PathBuf) -> Option<PathBuf> {
        path.extension().map(PathBuf::from)
    }
    pub async fn rv_file_stem(path: PathBuf) -> Option<PathBuf> {
        path.file_stem().map(PathBuf::from)
    }
    pub async fn rv_with_file_name(path: PathBuf, name: PathBuf) -> PathBuf {
        path.with_file_name(name)
    }
    pub async fn rv_join_path(base: PathBuf, child: PathBuf) -> PathBuf {
        base.join(child)
    }
    pub async fn rv_to_text(path: PathBuf) -> Option<String> {
        path.into_os_string().into_string().ok()
    }
    pub async fn rv_empty(path: PathBuf) -> bool {
        path.as_os_str().is_empty()
    }
    pub async fn rv_append_os(value: PathBuf, suffix: PathBuf) -> PathBuf {
        let mut name = value.into_os_string();
        name.push(suffix.as_os_str());
        name.into()
    }
    pub async fn rv_os_equal(left: PathBuf, right: PathBuf) -> bool {
        left.as_os_str() == right.as_os_str()
    }
    pub async fn rv_sibling(
        path: PathBuf,
        prefix: String,
        suffix: String,
    ) -> Result<PathBuf, String> {
        if prefix.contains(['/', '\\']) || suffix.contains(['/', '\\']) {
            return Err("invalid filename affix".into());
        }
        let mut name = std::ffi::OsString::from(prefix);
        name.push(path.file_name().ok_or("expected a filename")?);
        name.push(suffix);
        Ok(path.with_file_name(name))
    }
    pub type Lock = std::sync::Arc<std::fs::File>;
    /// Serialize writers on a stable directory inode without creating sidecars.
    pub fn rv_lock_dir(path: PathBuf) -> TaskFuture<Result<Lock, String>> {
        Box::pin(worker(move || {
            #[cfg(target_os = "linux")]
            let directory = {
                use rustix::fs::{open, Mode, OFlags};
                let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
                let fd = open(path, flags, Mode::empty())
                    .map_err(|e| e.to_string())?;
                std::fs::File::from(fd)
            };
            #[cfg(not(target_os = "linux"))]
            let directory = std::fs::File::open(path).map_err(|e| e.to_string())?;
            if !directory.metadata().map_err(|e| e.to_string())?.is_dir() {
                return Err("expected a directory to lock".into());
            }
            directory.lock().map_err(|e| e.to_string())?;
            Ok(std::sync::Arc::new(directory))
        }))
    }
    pub fn rv_lock(path: PathBuf) -> TaskFuture<Result<Lock, String>> {
        Box::pin(worker(move || {
            let mut options = std::fs::OpenOptions::new();
            options.read(true).write(true).create(true).truncate(false);
            #[cfg(target_os = "linux")]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options
                    .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
                    .mode(0o600);
            }
            let file = options.open(path).map_err(|e| e.to_string())?;
            if !file.metadata().map_err(|e| e.to_string())?.is_file() {
                return Err("lock must be a regular file".into());
            }
            file.lock().map_err(|e| e.to_string())?;
            Ok(std::sync::Arc::new(file))
        }))
    }
    #[derive(Clone)]
    pub struct Digest {
        pub p_size: u64,
        pub p_sha1: String,
    }
    pub fn rv_digest(path: PathBuf) -> TaskFuture<Result<Digest, String>> {
        Box::pin(worker(move || {
            use sha1::{Digest as _, Sha1};
            let mut file = regular_reader(&path)?;
            let mut hasher = Sha1::new();
            let size = std::io::copy(&mut file, &mut hasher).map_err(|e| e.to_string())?;
            Ok(Digest {
                p_size: size,
                p_sha1: format!("{:x}", hasher.finalize()),
            })
        }))
    }
    pub fn rv_replace_text(path: PathBuf, text: String) -> TaskFuture<Result<(), String>> {
        rv_replace_text_with_mode(path, text, 0o600)
    }
    pub fn rv_replace_text_with_mode(
        path: PathBuf,
        text: String,
        mode: u64,
    ) -> TaskFuture<Result<(), String>> {
        replace_text(path, text, mode, false, None)
    }
    pub fn rv_replace_text_preserving_mode(path: PathBuf, text: String) -> TaskFuture<Result<(), String>> {
        replace_text(path, text, 0o666, true, None)
    }
    pub fn rv_replace_text_exact(path:PathBuf,text:String,mode:Option<u64>)->TaskFuture<Result<(),String>> {
        replace_text(path,text,0o666,true,mode)
    }
    fn replace_text(path: PathBuf, text: String, mode: u64, preserve: bool, exact: Option<u64>) -> TaskFuture<Result<(), String>> {
        Box::pin(worker(move || {
            use std::io::Write;
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(std::path::Path::new("."));
            let mut prior = None;
            if preserve {
                match std::fs::symlink_metadata(&path) {
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        return Err(format!("refusing to atomically replace symbolic link {}", path.display()));
                    }
                    Ok(metadata) => prior = Some(metadata.permissions()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("failed to inspect permissions for {}: {e}", path.display())),
                }
            }
            #[cfg(unix)]
            if let Some(bits)=exact {
                use std::os::unix::fs::PermissionsExt;
                if bits>0o777 {return Err("invalid Unix permission mode".into());}
                prior=Some(std::fs::Permissions::from_mode(bits as u32));
            }
            #[cfg(not(unix))] let _ = exact;
            let mut tmp = super::output_file::temporary(parent, if prior.is_some() { 0o600 } else { mode }).map_err(|e| e.to_string())?;
            if let Some(permissions) = prior {
                #[cfg(unix)]
                let permissions = {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::Permissions::from_mode(permissions.mode() & 0o777)
                };
                tmp.as_file().set_permissions(permissions).map_err(|e| e.to_string())?;
            }
            tmp.write_all(text.as_bytes())
                .and_then(|_| tmp.as_file().sync_all())
                .map_err(|e| e.to_string())?;
            tmp.persist(&path).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            std::fs::File::open(parent)
                .and_then(|dir| dir.sync_all())
                .map_err(|e| e.to_string())?;
            Ok(())
        }))
    }
    pub fn rv_checked_join(base: PathBuf, relative: String) -> TaskFuture<Result<PathBuf, String>> {
        Box::pin(worker(move || {
            let mut path = base;
            for name in relative.split('/') {
                if name.is_empty()
                    || matches!(name, "." | "..")
                    || name.contains(['\\', '\0'])
                    || std::path::Path::new(name)
                        .components()
                        .any(|c| !matches!(c, std::path::Component::Normal(_)))
                {
                    return Err("expected relative path components".into());
                }
                path.push(name);
                match std::fs::symlink_metadata(&path) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        return Err(format!(
                            "path traverses a symbolic link: {}",
                            path.display()
                        ))
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.to_string()),
                }
            }
            Ok(path)
        }))
    }
    pub fn rv_exists(path: PathBuf) -> TaskFuture<Result<bool, String>> {
        Box::pin(worker(move || path.try_exists().map_err(|e| e.to_string())))
    }
    #[derive(Clone)]
    pub struct Directory {
        pub p_location: String,
        pub p_parent: String,
        pub p_children: RvList<String>,
    }
    pub fn rv_directory(path: PathBuf) -> TaskFuture<Result<Directory, String>> {
        Box::pin(worker(move || {
            let path = path.canonicalize().map_err(|e| e.to_string())?;
            let mut children = Vec::new();
            let mut bytes = 0;
            for entry in std::fs::read_dir(&path).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                    if let Ok(name) = entry.file_name().into_string() {
                        bytes += name.len();
                        if children.len() >= 8192 || bytes > 131072 {
                            return Err("directory listing exceeds the display limit; enter a subdirectory path".into());
                        }
                        children.push(name);
                    }
                }
            }
            children.sort();
            Ok(Directory {
                p_location: path
                    .to_str()
                    .ok_or("directory path requires UTF-8")?
                    .to_owned(),
                p_parent: path.parent().and_then(|p| p.to_str()).unwrap_or("").into(),
                p_children: RvList::new(children),
            })
        }))
    }
    pub fn rv_create_dirs(path: PathBuf) -> TaskFuture<Result<(), String>> {
        Box::pin(worker(move || {
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())
        }))
    }
    pub fn rv_create_text(path: PathBuf, text: String) -> TaskFuture<Result<bool, String>> {
        Box::pin(worker(move || {
            use std::io::Write;
            let dir = path
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .unwrap_or(std::path::Path::new("."));
            let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
            tmp.write_all(text.as_bytes())
                .and_then(|_| tmp.as_file().sync_all())
                .map_err(|e| e.to_string())?;
            match tmp.persist_noclobber(path) {
                Ok(_) => Ok(true),
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
                Err(e) => Err(e.to_string()),
            }
        }))
    }
}
pub mod env {
    pub async fn rv_process_id() -> u64 {
        u64::from(std::process::id())
    }

    use super::*;
    pub async fn rv_path(name: String) -> Option<PathBuf> {
        std::env::var_os(name).map(PathBuf::from)
    }
    pub async fn rv_get(name: String) -> Option<String> {
        std::env::var(name).ok()
    }
    pub async fn rv_os() -> String {
        std::env::consts::OS.into()
    }
}

#[cfg(target_os = "linux")]
mod private_state;
#[cfg(target_os = "linux")]
pub mod service;
#[cfg(target_os = "linux")]
pub mod vault;

pub mod desktop;

#[cfg(not(target_os = "linux"))]
mod admin_unavailable;
#[cfg(not(target_os = "linux"))]
pub use admin_unavailable::{service,vault};
