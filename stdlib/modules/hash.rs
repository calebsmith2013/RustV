// SPDX-License-Identifier: GPL-3.0-only
//! BLAKE3 states are immutable snapshots. Branch from a prefix without
//! holding a lock or changing the result seen by another task.
use std::sync::Arc;
mod checksums {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/checksum.rs"));
}

pub async fn rv_adler32(data: Arc<[u8]>) -> u64 {
    checksums::rustv::rv_adler32(&data)
}

pub async fn rv_adler32_append(previous: u64, data: Arc<[u8]>) -> u64 {
    checksums::rustv::rv_adler32_append(previous, &data)
}

pub async fn rv_crc32(data: Arc<[u8]>) -> u64 {
    checksums::rustv::rv_crc32(&data)
}

pub async fn rv_crc32_append(previous: u64, data: Arc<[u8]>) -> u64 {
    checksums::rustv::rv_crc32_append(previous, &data)
}

#[cfg(not(target_family = "wasm"))]
use {
    super::io::Reader,
    rustv_std::{prelude::TaskFuture, worker},
    std::path::PathBuf,
};

#[derive(Clone)]
pub struct Blake3(Arc<blake3::Hasher>);

#[cfg(not(target_family = "wasm"))]
#[derive(Clone)]
pub struct Pool(Arc<rayon_core::ThreadPool>);

pub async fn rv_blake3() -> Blake3 {
    Blake3(Arc::new(blake3::Hasher::new()))
}

pub async fn rv_keyed(key: Arc<[u8]>) -> Result<Blake3, String> {
    let key = key
        .as_ref()
        .try_into()
        .map_err(|_| "expected 32 BLAKE3 key bytes")?;
    Ok(Blake3(Arc::new(blake3::Hasher::new_keyed(key))))
}

pub async fn rv_derive_key(context: String) -> Blake3 {
    Blake3(Arc::new(blake3::Hasher::new_derive_key(&context)))
}

pub async fn rv_update(mut state: Blake3, bytes: Arc<[u8]>) -> Blake3 {
    Arc::make_mut(&mut state.0).update(&bytes);
    state
}

#[cfg(not(target_family = "wasm"))]
pub fn rv_read(mut state: Blake3, stream: Reader) -> TaskFuture<Result<Blake3, String>> {
    Box::pin(worker(move || {
        stream.with_reader(|input| {
            Arc::make_mut(&mut state.0).update_reader(input)?;
            Ok(state)
        })
    }))
}

#[cfg(not(target_family = "wasm"))]
pub fn rv_pool(threads: u64) -> TaskFuture<Result<Pool, String>> {
    Box::pin(worker(move || {
        let n = usize::try_from(threads).map_err(|e| e.to_string())?;
        if n > rayon_core::max_num_threads() {
            return Err(format!(
                "thread count exceeds {}",
                rayon_core::max_num_threads()
            ));
        }
        let pool = rayon_core::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Pool(Arc::new(pool)))
    }))
}

#[cfg(not(target_family = "wasm"))]
pub fn rv_mapped(
    mut state: Blake3,
    path: PathBuf,
    pool: Pool,
) -> TaskFuture<Result<Blake3, String>> {
    Box::pin(worker(move || {
        pool.0.install(move || {
            Arc::make_mut(&mut state.0)
                .update_mmap_rayon(path)
                .map_err(|e| e.to_string())?;
            Ok(state)
        })
    }))
}

pub async fn rv_digest(state: Blake3) -> Arc<[u8]> {
    Arc::from(state.0.finalize().as_bytes().as_slice())
}

pub async fn rv_output(state: Blake3, offset: u64, length: u64) -> Result<Arc<[u8]>, String> {
    if length > 16 * 1024 * 1024 {
        return Err("read at most 16 MiB of hash output per call".into());
    }
    let mut output = state.0.finalize_xof();
    output.set_position(offset);
    let mut buf = vec![0; length as usize];
    output.fill(&mut buf);
    Ok(Arc::from(buf))
}

pub async fn rv_equal(first: Arc<[u8]>, second: Arc<[u8]>) -> bool {
    constant_time_eq::constant_time_eq(&first, &second)
}
