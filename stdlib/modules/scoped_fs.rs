// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

fn confined_file(root: &Path, relative: &str) -> io::Result<File> {
    let path = Path::new(relative);
    if path.as_os_str().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(io::Error::other("expected a repository-relative path"));
    }
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{open, openat, Mode, OFlags};
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
        let mut current = open(root, flags | OFlags::DIRECTORY, Mode::empty())?;
        let mut components = path.components().peekable();
        while let Some(component) = components.next() {
            let mode = if components.peek().is_some() {
                flags | OFlags::DIRECTORY
            } else {
                flags
            };
            current = openat(&current, component.as_os_str(), mode, Mode::empty())?;
        }
        let file = File::from(current);
        if !file.metadata()?.is_file() {
            return Err(io::Error::other("expected a regular file"));
        }
        Ok(file)
    }
    #[cfg(not(target_os = "linux"))]
    {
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
        use sha1::{Digest, Sha1};
        let file = confined_file(&root, &relative).map_err(|e| e.to_string())?;
        let m = file.metadata().map_err(|e| e.to_string())?;
        let mut digest = Sha1::new();
        digest.update(m.len().to_le_bytes());
        let modified = m
            .modified()
            .map_err(|e| e.to_string())?
            .duration_since(UNIX_EPOCH)
            .ok();
        digest.update(modified.map_or(0, |d| d.as_nanos()).to_le_bytes());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            digest.update(m.dev().to_le_bytes());
            digest.update(m.ino().to_le_bytes());
            digest.update(m.ctime().to_le_bytes());
            digest.update(m.ctime_nsec().to_le_bytes());
        }
        #[cfg(not(unix))]
        std::io::copy(&mut &file, &mut digest).map_err(|e| e.to_string())?;
        let digest = digest.finalize();
        Ok(ScopedFileInfo {
            p_size: m.len(),
            p_stamp: format!("{digest:x}"),
            p_change_stamp: u64::from_le_bytes(digest[..8].try_into().unwrap()),
        })
    }))
}
pub fn rv_read_scoped_regular(
    root: PathBuf,
    relative: String,
    maximum: u64,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        let file = confined_file(&root, &relative).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() > maximum {
            return Err("file exceeds size limit".into());
        }
        let mut data = Vec::new();
        file.take(maximum.saturating_add(1))
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > maximum {
            return Err("file exceeds size limit".into());
        }
        Ok(Arc::from(data))
    }))
}

pub fn rv_walk_regular(
    root: PathBuf,
    skip: RvList<String>,
    depth: u64,
) -> TaskFuture<Result<RvList<String>, String>> {
    Box::pin(worker(move || {
        let mut dirs = vec![(root.clone(), 0)];
        let mut files = Vec::new();
        while let Some((dir, level)) = dirs.pop() {
            for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                if kind.is_dir()
                    && level < depth
                    && !skip.elements().any(|s| entry.file_name() == s.as_str())
                {
                    dirs.push((entry.path(), level + 1));
                } else if kind.is_file() {
                    if let Some(relative) = entry
                        .path()
                        .strip_prefix(&root)
                        .ok()
                        .and_then(|p| p.to_str())
                    {
                        files.push(relative.replace(std::path::MAIN_SEPARATOR, "/"));
                    }
                }
            }
        }
        files.sort();
        Ok(RvList::new(files))
    }))
}
