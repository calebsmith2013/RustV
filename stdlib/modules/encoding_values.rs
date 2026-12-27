// SPDX-License-Identifier: GPL-3.0-only
//! UTF-8 and scalar encodings shared by native, standalone and browser builds.
use std::sync::Arc;

pub async fn rv_bytes(text: String) -> Arc<[u8]> {
    crate::bytes::rustv::rv_bytes(text)
}
pub async fn rv_text(bytes: Arc<[u8]>) -> Result<String, String> {
    crate::bytes::rustv::rv_text(bytes)
}
// Scalar helpers called only within this module can leave unused async adapters.
#[allow(dead_code, unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
mod conversions {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/encoding.rs"));
}
pub use conversions::{
    rv_base64, rv_decode64, rv_decode_utf16, rv_hex, rv_hex_int, rv_hex_upper, rv_read_uint_be,
    rv_read_uint_le, rv_u64_le, rv_uint_be, rv_uint_le, rv_unhex,
};

// The synchronous module reads borrowed file chunks with no asynchronous
// callback per byte. Native files and in-memory programs share all rounds.
pub(crate) mod digests {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/digests.rs"));
}

use digests::rustv as hashes;
#[cfg(not(target_family = "wasm"))]
#[path = "hash/digest_stream.rs"]
mod stream;
#[cfg(not(target_family = "wasm"))]
pub use stream::Sha1;
#[cfg(not(target_family = "wasm"))]
#[path = "hash/sha256_stream.rs"]
mod stream256;
#[cfg(not(target_family = "wasm"))]
pub use stream256::Sha256;
