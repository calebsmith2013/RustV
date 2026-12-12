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
        metadata_stamp(&metadata)
    }))
}

pub(super) fn metadata_stamp(metadata: &fs::Metadata) -> Result<FileStamp, String> {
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
}

pub fn rv_entry_exists(path: PathBuf) -> TaskFuture<Result<bool, String>> {
    Box::pin(worker(move || match fs::symlink_metadata(&path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("cannot inspect {}: {e}", path.display())),
    }))
}

#[derive(Clone)]
pub struct DirectoryEntry {
    pub p_path: PathBuf,
    pub p_kind: String,
}

pub fn rv_entries(
    directory: PathBuf,
) -> TaskFuture<Result<rustv_std::RvList<DirectoryEntry>, String>> {
    Box::pin(worker(move || {
        let mut entries = Vec::new();
        for entry in fs::read_dir(&directory)
            .map_err(|e| format!("cannot read {}: {e}", directory.display()))?
        {
            let entry = entry.map_err(|e| format!("cannot read {}: {e}", directory.display()))?;
            let path = entry.path();
            let ty = entry
                .file_type()
                .map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;
            let kind = if ty.is_symlink() {
                "link"
            } else if ty.is_dir() {
                "directory"
            } else if ty.is_file() {
                "file"
            } else {
                "other"
            };
            entries.push(DirectoryEntry {
                p_path: path,
                p_kind: kind.into(),
            });
        }
        entries.sort_unstable_by(|a, b| a.p_path.cmp(&b.p_path));
        Ok(rustv_std::RvList::new(entries))
    }))
}

/// Check and remove on one blocking worker. The stamp is an optimistic
/// concurrency check, not a lock against other writers.
pub fn rv_remove_stamped(path: PathBuf, stamp: FileStamp) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        #[cfg(unix)]
        let directory = {
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(std::path::Path::new("."));
            fs::File::open(parent).map_err(|e| format!("cannot open {}: {e}", parent.display()))?
        };
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;
        if !metadata.is_file() || metadata_stamp(&metadata)? != stamp {
            return Err(format!("{} changed before removal", path.display()));
        }
        fs::remove_file(&path).map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
        #[cfg(unix)]
        directory
            .sync_all()
            .map_err(|e| format!("cannot sync parent of {}: {e}", path.display()))?;
        Ok(())
    }))
}
