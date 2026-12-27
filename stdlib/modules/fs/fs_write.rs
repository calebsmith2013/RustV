// SPDX-License-Identifier: GPL-3.0-only
//! Filesystem primitives for core/fs/fs_write.rv. A single worker owns each
//! temporary file for the entire write, sync and atomic rename.

use rustv_std::{prelude::TaskFuture, worker};
use std::{
    cell::Cell,
    fs,
    io,
    path::{Path, PathBuf},
};

mod host {
    use super::*;

    pub(super) fn rv_unix_modes() -> bool {
        cfg!(unix)
    }

    pub(super) fn rv_parent(name: PathBuf) -> Option<PathBuf> {
        name.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from)
    }

    pub(super) fn rv_show(name: PathBuf) -> String {
        name.display().to_string()
    }

    pub(super) fn rv_sync_directory(folder: PathBuf) -> Result<(), String> {
        fs::File::open(folder)
            .and_then(|dir| dir.sync_all())
            .map_err(|e| e.to_string())
    }
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/fs_write.rs"));

#[derive(Default)]
struct Output {
    temporary: Cell<Option<rustv_temp::NamedFile>>,
    #[cfg(not(unix))]
    prior: Cell<Option<fs::Permissions>>,
}

impl Output {
    fn inspect(&self, file: &Path) -> Result<Option<rustv::rv__Prior>, String> {
        let metadata = match fs::symlink_metadata(file) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            u64::from(metadata.permissions().mode())
        };
        #[cfg(not(unix))]
        let mode = {
            self.prior.set(Some(metadata.permissions()));
            0
        };
        Ok(Some(rustv::rv__Prior(metadata.is_symlink(), mode)))
    }

    fn stage(
        &self,
        folder: &Path,
        data: &str,
        initial: u64,
        mode: Option<u64>,
    ) -> Result<(), String> {
        let mut tmp = super::output_file::temporary(folder, initial).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        let permissions = {
            use std::os::unix::fs::PermissionsExt;
            mode.map(|bits| fs::Permissions::from_mode(bits as u32))
        };
        #[cfg(not(unix))]
        let permissions = mode.and_then(|_| self.prior.take());
        if let Some(permissions) = permissions {
            tmp.as_file()
                .set_permissions(permissions)
                .map_err(|e| e.to_string())?;
        }
        crate::io::write_buffer(&mut tmp, data.as_bytes())
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        self.temporary.set(Some(tmp));
        Ok(())
    }

    fn staged(&self) -> rustv_temp::NamedFile {
        self.temporary
            .take()
            .expect("file staged before publication")
    }

    fn publish(&self, file: &Path) -> Result<(), String> {
        self.staged()
            .persist(file)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn create(&self, file: &Path) -> Result<bool, String> {
        match self.staged().persist_noclobber(file) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e.to_string()),
        }
    }
}

pub fn rv_create_text(path: PathBuf, text: String) -> TaskFuture<Result<bool, String>> {
    Box::pin(worker(move || {
        let out = Output::default();
        rustv::rv_create_text(
            path.clone(),
            |dir, mode| out.stage(&dir, &text, mode, None),
            || out.create(&path),
        )
    }))
}

pub fn rv_replace_text(path: PathBuf, text: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let out = Output::default();
        rustv::rv_replace_text(
            path.clone(),
            |dir, initial, mode| out.stage(&dir, &text, initial, mode),
            || out.publish(&path),
        )
    }))
}

pub fn rv_replace_text_with_mode(
    path: PathBuf,
    text: String,
    mode: u64,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let out = Output::default();
        rustv::rv_replace_text_with_mode(
            path.clone(),
            mode,
            |dir, initial, bits| out.stage(&dir, &text, initial, bits),
            || out.publish(&path),
        )
    }))
}

pub fn rv_replace_text_preserving_mode(
    path: PathBuf,
    text: String,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let out = Output::default();
        rustv::rv_replace_text_preserving_mode(
            path.clone(),
            || out.inspect(&path),
            |dir, initial, mode| out.stage(&dir, &text, initial, mode),
            || out.publish(&path),
        )
    }))
}

pub fn rv_replace_text_exact(
    path: PathBuf,
    text: String,
    mode: Option<u64>,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let out = Output::default();
        rustv::rv_replace_text_exact(
            path.clone(),
            mode,
            || out.inspect(&path),
            |dir, initial, bits| out.stage(&dir, &text, initial, bits),
            || out.publish(&path),
        )
    }))
}

pub type Lock = std::sync::Arc<fs::File>;

fn acquire(handle: Lock) -> Result<(), String> {
    handle.lock().map_err(|e| e.to_string())
}

pub fn rv_lock(path: PathBuf) -> TaskFuture<Result<Lock, String>> {
    Box::pin(worker(move || {
        rustv::rv_lock(
            |_mode| {
                let mut options = fs::OpenOptions::new();
                options.read(true).write(true).create(true).truncate(false);
                #[cfg(target_os = "linux")]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options
                        .custom_flags(rustv_std::unix::nofollow().map_err(|e| e.to_string())?)
                        .mode(_mode as u32);
                }
                let file = options.open(&path).map_err(|e| e.to_string())?;
                let regular = file.metadata().map_err(|e| e.to_string())?.is_file();
                Ok((Lock::new(file), regular))
            },
            acquire,
        )
    }))
}

pub fn rv_lock_dir(path: PathBuf) -> TaskFuture<Result<Lock, String>> {
    Box::pin(worker(move || {
        rustv::rv_lock_dir(
            || {
                #[cfg(target_os = "linux")]
                let directory = rustv_std::unix::open_folder(&path).map_err(|e| e.to_string())?;
                #[cfg(not(target_os = "linux"))]
                let directory = fs::File::open(&path).map_err(|e| e.to_string())?;
                let folder = directory.metadata().map_err(|e| e.to_string())?.is_dir();
                Ok((Lock::new(directory), folder))
            },
            acquire,
        )
    }))
}
