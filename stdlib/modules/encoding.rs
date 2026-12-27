// SPDX-License-Identifier: GPL-3.0-only
//! Text and binary encodings shared with standalone web games.
use rustv_std::RvList;
#[cfg(not(target_family = "wasm"))]
use rustv_std::prelude::TaskFuture;
use std::sync::Arc;
#[path = "encoding_values.rs"]
mod values;
pub use values::*;

/// Open an AES-GCM message whose 16-byte authentication tag follows its ciphertext.
#[cfg(not(target_family = "wasm"))]
pub fn rv_open_aes256_gcm(
    key: Arc<[u8]>,
    nonce: Arc<[u8]>,
    sealed: Arc<[u8]>,
    associated: Arc<[u8]>,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(super::crypto::rv_open_aes256_gcm(key, nonce, sealed, associated))
}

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

pub async fn rv_sha1(bytes: Arc<[u8]>) -> String {
    hashes::rv_sha1(bytes)
}
pub async fn rv_sha1_parts(parts: RvList<Arc<[u8]>>) -> String {
    hashes::rv_sha1_parts(hashes::RvList::from_shared(parts.into_shared()))
}
pub async fn rv_sha1_bucket(value: String, dimensions: u64) -> u64 {
    hashes::rv_sha1_bucket(value, dimensions)
}

pub async fn rv_sha256(bytes: Arc<[u8]>) -> String {
    hashes::rv_sha256(bytes)
}
pub async fn rv_sha256_parts(parts: RvList<Arc<[u8]>>) -> String {
    hashes::rv_sha256_parts(hashes::RvList::from_shared(parts.into_shared()))
}
