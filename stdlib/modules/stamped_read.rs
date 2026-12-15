// SPDX-License-Identifier: GPL-3.0-only
//! Snapshot-checked operations on regular files, each on one blocking worker.
use super::{
    file_stamp::{metadata_stamp, FileStamp},
    fs::{read_limited, regular_reader},
};
use memchr::memmem::Finder;
use rustv_std::{prelude::TaskFuture, worker};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn with_file<T>(
    path: &Path,
    stamp: &FileStamp,
    read: impl FnOnce(&mut File) -> Result<T, String>,
) -> Result<T, String> {
    let mut file = regular_reader(path)?;
    let current = |file: &File| metadata_stamp(&file.metadata().map_err(|e| e.to_string())?);
    if current(&file)? != *stamp {
        return Err(format!("{} changed before it was opened", path.display()));
    }
    let result = read(&mut file)?;
    let after = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !after.is_file() || current(&file)? != *stamp || metadata_stamp(&after)? != *stamp {
        return Err(format!("{} changed while being read", path.display()));
    }
    Ok(result)
}

pub fn rv_read_stamped(
    path: PathBuf,
    stamp: FileStamp,
    maximum: u64,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        if stamp.p_size > maximum {
            return Err("file exceeds size limit".into());
        }
        with_file(&path, &stamp, |file| read_limited(file, maximum))
    }))
}

pub fn rv_read_range_stamped(
    path: PathBuf,
    stamp: FileStamp,
    offset: u64,
    length: u64,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        if offset > stamp.p_size || length > stamp.p_size - offset {
            return Err("range outside stamped file".into());
        }
        with_file(&path, &stamp, |file| {
            file.seek(SeekFrom::Start(offset))
                .map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            file.take(length)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() as u64 != length {
                return Err("short read from stamped file".into());
            }
            Ok(Arc::from(bytes))
        })
    }))
}

pub fn rv_sha256_stamped(path: PathBuf, stamp: FileStamp) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        with_file(&path, &stamp, |file| {
            let mut hash = Sha256::new();
            let mut input = file.take(stamp.p_size.saturating_add(1));
            let count = io::copy(&mut input, &mut hash).map_err(|e| e.to_string())?;
            if count != stamp.p_size {
                return Err("file size differs from stamp".into());
            }
            Ok(format!("{:x}", hash.finalize()))
        })
    }))
}

pub fn rv_find_stamped(
    path: PathBuf,
    stamp: FileStamp,
    needle: Arc<[u8]>,
) -> TaskFuture<Result<Option<u64>, String>> {
    Box::pin(worker(move || {
        with_file(&path, &stamp, |file| {
            find(file, stamp.p_size, &needle).map_err(|e| e.to_string())
        })
    }))
}

fn find(file: &mut File, size: u64, needle: &[u8]) -> io::Result<Option<u64>> {
    if needle.is_empty() {
        return Ok(Some(0));
    }
    if needle.len() as u64 > size {
        return Ok(None);
    }

    // Keep enough of the last block to cover every possible split match.
    // Read at least that much new data per iteration even for long patterns.
    let overlap = needle.len() - 1;
    let block = (64 * 1024).max(needle.len());
    let capacity = block
        .checked_add(overlap)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(capacity)
        .map_err(io::Error::other)?;
    buffer.resize(capacity, 0);
    let finder = Finder::new(needle);
    let mut offset = 0;
    let mut carry = 0;
    while offset < size {
        let next = (size - offset).min(block as u64) as usize;
        let end = carry + next;
        file.read_exact(&mut buffer[carry..end])?;
        if let Some(index) = finder.find(&buffer[..end]) {
            return Ok(Some(offset - carry as u64 + index as u64));
        }
        offset += next as u64;
        if offset < size {
            buffer.copy_within(end - overlap..end, 0);
            carry = overlap;
        }
    }
    Ok(None)
}
