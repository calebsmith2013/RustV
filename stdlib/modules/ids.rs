// SPDX-License-Identifier: GPL-3.0-only
//! Typed sortable identifiers and short text identifiers.
pub use bson::oid::ObjectId;
use std::sync::{Arc, Mutex};
pub use ulid::Ulid;

pub async fn rv_ulid() -> Ulid {
    Ulid::new()
}

pub async fn rv_parse_ulid(text: String) -> Result<Ulid, String> {
    // 26 base32 digits span 130 bits. Reject encodings with the top two
    // bits set instead of silently truncating a value to 128 bits.
    if !matches!(text.as_bytes().first(), Some(b'0'..=b'7')) {
        return Err("ULID must start with a digit from 0 to 7".into());
    }
    Ulid::from_string(&text).map_err(|e| e.to_string())
}

pub async fn rv_ulid_text(value: Ulid) -> String {
    value.to_string()
}

pub async fn rv_ulid_ms(value: Ulid) -> u64 {
    value.timestamp_ms()
}

pub async fn rv_ulid_bytes(value: Ulid) -> Arc<[u8]> {
    Arc::from(value.to_bytes().as_slice())
}

pub async fn rv_ulid_from_bytes(bytes: Arc<[u8]>) -> Result<Ulid, String> {
    let array = bytes
        .as_ref()
        .try_into()
        .map_err(|_| "expected a 16-byte ULID")?;
    Ok(Ulid::from_bytes(array))
}

pub async fn rv_ulid_from_parts(unix_ms: u64, entropy: Arc<[u8]>) -> Result<Ulid, String> {
    if unix_ms >= 1 << 48 || entropy.len() != 10 {
        return Err("ULID requires a 48-bit timestamp and ten bytes of entropy".into());
    }
    let mut parts = [0; 16];
    parts[..6].copy_from_slice(&unix_ms.to_be_bytes()[2..]);
    parts[6..].copy_from_slice(&entropy);
    Ok(Ulid::from_bytes(parts))
}

#[derive(Clone)]
pub struct Sequence(Arc<Mutex<ulid::Generator>>);

pub async fn rv_sequence() -> Sequence {
    Sequence(Arc::new(Mutex::new(ulid::Generator::new())))
}

pub async fn rv_next(source: Sequence) -> Result<Ulid, String> {
    source
        .0
        .lock()
        .map_err(|_| "ULID generator unavailable")?
        .generate()
        .map_err(|e| e.to_string())
}

pub async fn rv_object_id() -> ObjectId {
    ObjectId::new()
}

pub async fn rv_parse_object(text: String) -> Result<ObjectId, String> {
    ObjectId::parse_str(text).map_err(|e| e.to_string())
}

pub async fn rv_object_text(value: ObjectId) -> String {
    value.to_hex()
}

pub async fn rv_object_ms(value: ObjectId) -> u64 {
    value.timestamp().timestamp_millis() as u64
}

pub async fn rv_object_bytes(value: ObjectId) -> Arc<[u8]> {
    Arc::from(value.bytes().as_slice())
}

pub async fn rv_object_from_bytes(bytes: Arc<[u8]>) -> Result<ObjectId, String> {
    let array = bytes
        .as_ref()
        .try_into()
        .map_err(|_| "expected a 12-byte ObjectId")?;
    Ok(ObjectId::from_bytes(array))
}

fn checked_length(length: u64) -> Result<usize, String> {
    if !(1..=65536).contains(&length) {
        return Err("NanoID length must be between 1 and 65536".into());
    }
    Ok(length as usize)
}

pub async fn rv_nanoid(length: u64) -> Result<String, String> {
    let length = checked_length(length)?;
    Ok(nanoid::nanoid!(length))
}

pub async fn rv_nanoid_with(length: u64, alphabet: String) -> Result<String, String> {
    let length = checked_length(length)?;
    // This generator counts output bytes. Multibyte characters may skip
    // the requested length and prevent it from ever finishing.
    if !(2..=128).contains(&alphabet.len()) || !alphabet.is_ascii() {
        return Err("NanoID requires between 2 and 128 distinct ASCII characters".into());
    }
    let mut seen = [false; 128];
    for byte in alphabet.bytes() {
        if std::mem::replace(&mut seen[byte as usize], true) {
            return Err("duplicate NanoID alphabet character".into());
        }
    }
    let symbols: Vec<char> = alphabet.chars().collect();
    Ok(nanoid::nanoid!(length, &symbols))
}

pub async fn rv_cuid1() -> Result<String, String> {
    // cuid 2 returns a string directly. Keep the RustV result<text> API.
    Ok(cuid::cuid1())
}

pub async fn rv_cuid2() -> String {
    cuid::cuid2()
}

pub async fn rv_is_cuid1(text: String) -> bool {
    text.is_ascii() && cuid::is_cuid1(text)
}

pub async fn rv_is_cuid2(text: String) -> bool {
    cuid::is_cuid2(text)
}
