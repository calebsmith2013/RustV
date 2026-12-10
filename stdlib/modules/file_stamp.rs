// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::{prelude::TaskFuture, worker};
use std::{fs, io, path::PathBuf};

#[derive(Clone, PartialEq, Eq)]
pub struct FileStamp {
    pub p_size: u64,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64, i64, i64),
    #[cfg(not(unix))]
    modified: std::time::SystemTime,
}

pub fn rv_file_stamp(path: PathBuf) -> TaskFuture<Result<FileStamp, String>> {
    Box::pin(worker(move || {
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;
        if !metadata.is_file() {
            return Err(format!("{} is not a regular file", path.display()));
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(FileStamp {
            p_size: metadata.len(),
            #[cfg(unix)]
            identity: (
                metadata.dev(),
                metadata.ino(),
                metadata.mtime(),
                metadata.mtime_nsec(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            ),
            #[cfg(not(unix))]
            modified: metadata.modified().map_err(|e| e.to_string())?,
        })
    }))
}

pub fn rv_entry_exists(path: PathBuf) -> TaskFuture<Result<bool, String>> {
    Box::pin(worker(move || match fs::symlink_metadata(&path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("cannot inspect {}: {e}", path.display())),
    }))
}
