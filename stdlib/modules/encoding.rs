// SPDX-License-Identifier: GPL-3.0-only
//! Text and binary encodings shared with standalone web games.
use rustv_std::RvList;
#[cfg(not(target_family = "wasm"))]
#[cfg(feature = "full")]
use rustv_std::{prelude::TaskFuture, worker};
use std::sync::Arc;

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
/// Decode complete code units in the specified byte order. A BOM is data.
pub async fn rv_decode_utf16(data: Arc<[u8]>, little: bool, limit: u64) -> Option<String> {
    let (pairs, remainder) = data.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    let units = pairs.iter().map(|&pair| {
        if little { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) }
    });
    let mut text = String::new();
    for scalar in char::decode_utf16(units) {
        let ch = scalar.ok()?;
        if ch.len_utf8() as u64 > limit - text.len() as u64 {
            return None;
        }
        text.push(ch);
    }
    Some(text)
}
pub async fn rv_hex(bytes: Arc<[u8]>) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes.iter().copied() {
        encoded.push(char::from(DIGITS[usize::from(byte >> 4)]));
        encoded.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    encoded
}
pub async fn rv_hex_upper(bytes: Arc<[u8]>) -> String {
    ::hex::encode_upper(bytes)
}

pub async fn rv_hex_int(value: u64) -> String {
    format!("{value:x}")
}

pub async fn rv_unhex(value: String) -> Result<Arc<[u8]>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("hex value had odd length".into());
    }
    let nibble = |byte| {
        char::from(byte)
            .to_digit(16)
            .ok_or_else(|| "invalid hex digit".to_owned())
    };
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| Ok(((nibble(pair[0])? << 4) | nibble(pair[1])?) as u8))
        .collect::<Result<Vec<_>, _>>()
        .map(Arc::from)
}
/// Open an AES-GCM message whose 16-byte authentication tag follows its ciphertext.
#[cfg(not(target_family = "wasm"))]
#[cfg(feature = "full")]
pub fn rv_open_aes256_gcm(
    key: Arc<[u8]>,
    nonce: Arc<[u8]>,
    sealed: Arc<[u8]>,
    associated: Arc<[u8]>,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        if key.len() != 32 || nonce.len() != 12 || sealed.len() < 16 {
            return Err("invalid AES-256-GCM key, nonce or tag length".into());
        }
        let (ciphertext, tag) = sealed.split_at(sealed.len() - 16);
        #[cfg(unix)]
        let result = openssl::symm::decrypt_aead(
            openssl::symm::Cipher::aes_256_gcm(),
            &key,
            Some(&nonce),
            &associated,
            ciphertext,
            tag,
        )
        .map_err(|_| "AES-256-GCM authentication failed".to_owned());
        #[cfg(windows)]
        let result = super::windows_private::decrypt(&key, &nonce, &associated, ciphertext, tag);
        #[cfg(not(any(unix, windows)))]
        let result: Result<Vec<u8>, String> = Err("AES-256-GCM is unavailable on this target".into());
        result.map(Arc::from)
    }))
}
pub async fn rv_sha1(bytes: Arc<[u8]>) -> String {
    use sha1::Digest;
    format!("{:x}", sha1::Sha1::digest(bytes))
}
pub async fn rv_sha1_parts(parts: RvList<Arc<[u8]>>) -> String {
    use sha1::{Digest, Sha1};
    let mut digest = Sha1::new();
    for part in parts.elements() {
        digest.update(part);
    }
    format!("{:x}", digest.finalize())
}
pub async fn rv_u64_le(value: u64) -> Arc<[u8]> {
    Arc::from(value.to_le_bytes())
}

// Binary formats often use nonstandard widths, e.g. a 24-bit color.
// Require a lossless encoding even at the edges of the int range.
fn uint(value: u64, width: u64, little: bool) -> Result<Arc<[u8]>, String> {
    if !(1..=8).contains(&width) {
        return Err("integer width must be 1 to 8 bytes".into());
    }
    if width < 8 && value >> (width * 8) != 0 {
        return Err("integer does not fit the requested width".into());
    }
    let n = width as usize;
    Ok(if little {
        Arc::from(&value.to_le_bytes()[..n])
    } else {
        Arc::from(&value.to_be_bytes()[8 - n..])
    })
}

pub async fn rv_uint_le(value: u64, width: u64) -> Result<Arc<[u8]>, String> {
    uint(value, width, true)
}

pub async fn rv_uint_be(value: u64, width: u64) -> Result<Arc<[u8]>, String> {
    uint(value, width, false)
}

fn read_uint(data: &[u8], offset: u64, width: u64, little: bool) -> Option<u64> {
    if !(1..=8).contains(&width) {
        return None;
    }
    let n = width as usize;
    // Do not add an untrusted offset to the width or truncate it on wasm32.
    let field = data.get(usize::try_from(offset).ok()?..)?.get(..n)?;
    let mut padded = [0; 8];
    Some(if little {
        padded[..n].copy_from_slice(field);
        u64::from_le_bytes(padded)
    } else {
        padded[8 - n..].copy_from_slice(field);
        u64::from_be_bytes(padded)
    })
}

pub async fn rv_read_uint_le(data: Arc<[u8]>, offset: u64, width: u64) -> Option<u64> {
    read_uint(&data, offset, width, true)
}

pub async fn rv_read_uint_be(data: Arc<[u8]>, offset: u64, width: u64) -> Option<u64> {
    read_uint(&data, offset, width, false)
}

/// First two digest bytes in network order, reduced to a caller-selected dimension.
pub async fn rv_sha1_bucket(value: String, dimensions: u64) -> u64 {
    use sha1::Digest;
    let hash = sha1::Sha1::digest(value.as_bytes());
    u64::from(u16::from_be_bytes([hash[0], hash[1]]))
        .checked_rem(dimensions)
        .unwrap_or(0)
}
pub async fn rv_sha256(bytes: Arc<[u8]>) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}
pub async fn rv_sha256_parts(parts: RvList<Arc<[u8]>>) -> String {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    for part in parts.elements() {
        digest.update(part);
    }
    format!("{:x}", digest.finalize())
}
