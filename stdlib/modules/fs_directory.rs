// SPDX-License-Identifier: GPL-3.0-only
//! Temporary ownership and single-step publication of complete directories.
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// Never replace an entry another publisher has just created.
pub(super) fn publish_new(source: &Path, destination: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        renameat_with(CWD, source, CWD, destination, RenameFlags::NOREPLACE)?;
        Ok(())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
        fn wide(path: &Path) -> io::Result<Vec<u16>> {
            let mut name: Vec<_> = path.as_os_str().encode_wide().collect();
            if name.contains(&0) {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"));
            }
            name.push(0);
            Ok(name)
        }
        let from = wide(source)?;
        let to = wide(destination)?;
        // Both buffers are NUL-terminated and live through the call. Omit
        // REPLACE_EXISTING so a concurrent publisher keeps its directory.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "atomic directory publication unavailable",
    ))
}

pub(super) fn destination(path: PathBuf) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if path.file_name().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing destination name",
        ));
    }
    match fs::symlink_metadata(&path) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", path.display()),
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(e) => Err(e),
    }
}

pub(super) fn link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

fn directory_id(path: &Path) -> io::Result<same_file::Handle> {
    let info = fs::symlink_metadata(path)?;
    if !info.is_dir() || link(&info) {
        return Err(io::Error::other(
            "expected a directory, found a link or another entry",
        ));
    }
    same_file::Handle::from_path(path)
}

pub(super) struct Workspace {
    owned: Option<tempfile::TempDir>,
    identity: same_file::Handle,
}

impl Workspace {
    pub(super) fn new(parent: &Path) -> io::Result<Self> {
        let mut builder = tempfile::Builder::new();
        builder.prefix(".rustv-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let dir = builder.tempdir_in(parent)?;
        let identity = directory_id(dir.path())?;
        Ok(Self {
            owned: Some(dir),
            identity,
        })
    }

    pub(super) fn path(&self) -> &Path {
        self.owned.as_ref().unwrap().path()
    }

    fn verify(&self) -> io::Result<()> {
        if directory_id(self.path())? != self.identity {
            return Err(io::Error::other("temporary directory changed"));
        }
        Ok(())
    }

    pub(super) fn publish(&mut self, to: &Path) -> io::Result<()> {
        self.verify()?;
        publish_new(self.path(), to)?;
        // Never let the original name clean up a replacement after the move.
        let _ = self.owned.take().unwrap().keep();
        Ok(())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if self.owned.is_some() && self.verify().is_err() {
            // If someone exchanged the directory, it no longer belongs to us.
            self.owned.as_mut().unwrap().disable_cleanup(true);
        }
    }
}

#[derive(Clone)]
pub struct TempDir {
    pub p_path: PathBuf,
    workspace: Arc<Mutex<Option<Workspace>>>,
}

pub fn rv_temporary_in(parent: PathBuf) -> TaskFuture<Result<TempDir, String>> {
    Box::pin(worker(move || {
        let parent = std::path::absolute(parent).map_err(|e| e.to_string())?;
        let dir = Workspace::new(&parent).map_err(|e| e.to_string())?;
        Ok(TempDir {
            p_path: dir.path().to_owned(),
            workspace: Arc::new(Mutex::new(Some(dir))),
        })
    }))
}

pub fn rv_temporary() -> TaskFuture<Result<TempDir, String>> {
    rv_temporary_in(std::env::temp_dir())
}

fn finish<T>(
    dir: TempDir,
    action: impl FnOnce(&mut Workspace) -> io::Result<T>,
) -> Result<T, String> {
    let mut guard = dir
        .workspace
        .lock()
        .map_err(|_| "temporary directory unavailable")?;
    let live = guard
        .as_mut()
        .ok_or("temporary directory already consumed")?;
    live.verify().map_err(|e| e.to_string())?;
    let result = action(live);
    if live.owned.is_none() {
        *guard = None;
    }
    result.map_err(|e| e.to_string())
}

pub fn rv_keep_dir(dir: TempDir) -> TaskFuture<Result<PathBuf, String>> {
    Box::pin(worker(move || {
        finish(dir, |live| Ok(live.owned.take().unwrap().keep()))
    }))
}

pub fn rv_discard_dir(dir: TempDir) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        finish(dir, |live| live.owned.take().unwrap().close())
    }))
}

pub fn rv_publish_dir(dir: TempDir, path: PathBuf) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        finish(dir, |live| live.publish(&destination(path)?))
    }))
}

pub async fn rv_build_dir(
    path: PathBuf,
    build: impl AsyncFnOnce(PathBuf) -> Result<(), String>,
) -> Result<(), String> {
    let path = worker(move || destination(path))
        .await
        .map_err(|e| e.to_string())?;
    let stage = rv_temporary_in(path.parent().ok_or("missing parent")?.to_owned()).await?;
    build(stage.p_path.clone()).await?;
    rv_publish_dir(stage, path).await
}
