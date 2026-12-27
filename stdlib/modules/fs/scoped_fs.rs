// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

pub(super) fn confined_file(root: &Path, path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        rustv_std::unix::open_under(root, path)
    }
    #[cfg(not(unix))]
    {
        use std::path::Component;
        if path.as_os_str().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(io::Error::other("expected a repository-relative path"));
        }
        let root = root.canonicalize()?;
        let expected = root.join(path);
        if expected.canonicalize()? != expected || !fs::symlink_metadata(&expected)?.is_file() {
            return Err(io::Error::other(
                "expected a regular file under the selected directory",
            ));
        }
        File::open(expected)
    }
}

#[derive(Clone)]
pub struct ScopedFileInfo {
    pub p_size: u64,
    pub p_stamp: String,
    pub p_change_stamp: u64,
}
pub fn rv_scoped_file_info(
    root: PathBuf,
    relative: String,
) -> TaskFuture<Result<ScopedFileInfo, String>> {
    Box::pin(worker(move || {
        use crate::encoding::Sha1;
        use super::fs_read::rustv;
        let file = confined_file(&root, Path::new(&relative)).map_err(|e| e.to_string())?;
        let m = file.metadata().map_err(|e| e.to_string())?;
        let modified = m
            .modified()
            .map_err(|e| e.to_string())?
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            Some(rustv::rv__FileIdentity(
                m.dev(), m.ino(), m.ctime() as u64, m.ctime_nsec() as u64,
            ))
        };
        #[cfg(not(unix))]
        let identity = None;
        let (words, content) = rustv::rv_scoped_file_info(
            m.len(), modified as u64, (modified >> 64) as u64, identity,
        );
        let mut digest = Sha1::new();
        for word in words.as_slice() {
            digest.update(word.to_le_bytes());
        }
        if content {
            rustv::rv_digest(super::fs_read::blocks(&file, &mut digest))?;
        }
        let (p_stamp, p_change_stamp) = digest.stamp();
        Ok(ScopedFileInfo {
            p_size: m.len(),
            p_stamp,
            p_change_stamp,
        })
    }))
}
pub fn rv_read_scoped_regular(
    root: PathBuf,
    relative: String,
    maximum: u64,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        let file = confined_file(&root, Path::new(&relative)).map_err(|e| e.to_string())?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        let mut data = Vec::new();
        super::fs_read::rustv::rv_read_scoped_regular(size, maximum, |limit| {
            crate::io::read_prefix(&file, limit, &mut data)
                .map_err(|e| e.to_string())
        })?;
        Ok(Arc::from(data))
    }))
}

pub fn rv_walk_regular(
    root: PathBuf,
    skip: RvList<String>,
    depth: u64,
) -> TaskFuture<Result<RvList<String>, String>> {
    Box::pin(worker(move || {
        use super::fs_paths::rustv::{self, rv__Listed as Listed};
        let mut entries = None;
        let next = |folder: Option<PathBuf>| -> Result<Option<Listed>, String> {
            if let Some(dir) = folder {
                entries = Some(fs::read_dir(dir).map_err(|e| e.to_string())?);
            }
            let Some(entry) = entries.as_mut().expect("open directory").next() else {
                entries = None;
                return Ok(None);
            };
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            let item = if kind.is_dir() {
                Listed::v_Folder(entry.path(), entry.file_name().into_string().ok())
            } else if kind.is_file() {
                entry.path().strip_prefix(&root).ok().and_then(Path::to_str)
                    .map_or(Listed::v_Other, |name| Listed::v_File(name.into()))
            } else {
                Listed::v_Other
            };
            Ok(Some(item))
        };
        let skip = rustv::RvList::from_shared(skip.into_shared());
        let files = rustv::rv_walk_regular(root.clone(), skip, depth, cfg!(windows), next)?;
        Ok(RvList::from_shared(files.into_shared()))
    }))
}
