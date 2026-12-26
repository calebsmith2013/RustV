// SPDX-License-Identifier: GPL-3.0-only
//! Snapshot-checked operations on regular files, each on one blocking worker.
use super::{
    bytes::finder,
    encoding::Sha256,
    file_stamp::{metadata_stamp, FileStamp},
    fs::{read_limited, regular_reader},
    fs_read::rustv,
};
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs::{self, File},
    io::{self, Seek, SeekFrom},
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
        rustv::rv_read_stamped(stamp.p_size, maximum, |limit| {
            with_file(&path, &stamp, |file| read_limited(file, limit))
        })
    }))
}

pub fn rv_read_range_stamped(
    path: PathBuf,
    stamp: FileStamp,
    offset: u64,
    length: u64,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        rustv::rv_read_range_stamped(stamp.p_size, offset, length, |start, amount| {
            with_file(&path, &stamp, |file| {
                file.seek(SeekFrom::Start(start))
                    .map_err(|e| e.to_string())?;
                let mut data = Vec::new();
                crate::io::read_prefix(file, amount, &mut data)
                    .map_err(|e| e.to_string())?;
                rustv::rv__exact(data.len() as u64, amount)?;
                Ok(data.into())
            })
        })
    }))
}

pub fn rv_sha256_stamped(path: PathBuf, stamp: FileStamp) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        with_file(&path, &stamp, |file| {
            let mut hash = Sha256::new();
            rustv::rv_sha256_stamped(stamp.p_size, super::fs_read::blocks(file, &mut hash))?;
            Ok(hash.finish())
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
            let mut buffer = Vec::new();
            let mut search = None;
            rustv::rv_find_stamped(
                stamp.p_size,
                needle.len() as u64,
                |capacity, carry, count, keep| {
                    if buffer.is_empty() {
                        let size = usize::try_from(capacity).map_err(|_| {
                            io::Error::from(io::ErrorKind::InvalidInput).to_string()
                        })?;
                        buffer.try_reserve_exact(size).map_err(|e| e.to_string())?;
                        buffer.resize(size, 0);
                    }
                    let end = (carry + count) as usize;
                    crate::io::fill_input(file, &mut buffer[carry as usize..end], false)
                        .map_err(|e| e.to_string())?;
                    let index = search.get_or_insert_with(|| finder(&needle))(&buffer[..end]);
                    if index.is_none() && keep != 0 {
                        buffer.copy_within(end - keep as usize..end, 0);
                    }
                    Ok(index)
                },
            )
        })
    }))
}
