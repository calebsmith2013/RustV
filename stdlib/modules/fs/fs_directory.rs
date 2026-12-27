// SPDX-License-Identifier: GPL-3.0-only
//! Temporary ownership and single-step publication of complete directories.
use rustv_std::{prelude::TaskFuture, worker};
use rustv_temp::Entry;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub(super) use rustv_temp::publish_new;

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
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

pub(super) struct Workspace {
    owned: Option<Entry>,
}

impl Workspace {
    pub(super) fn new(parent: PathBuf) -> Result<Self, String> {
        let guard = std::cell::OnceCell::new();
        rustv::rv_temporary_in(
            parent,
            |parent, prefix| {
                let entry = Entry::directory(&parent, &prefix).map_err(|e| e.to_string())?;
                let name = entry.path().to_owned();
                guard.set(entry).map_err(|_| "directory already reserved")?;
                Ok(name)
            },
            |name| {
                guard
                    .get()
                    .expect("directory reserved")
                    .matches(&name)
                    .map_err(|e| e.to_string())
            },
        )?;
        Ok(Self { owned: guard.into_inner() })
    }

    pub(super) fn path(&self) -> &Path {
        self.owned.as_ref().unwrap().path()
    }

    pub(super) fn is_same_directory(&self, path: &Path) -> io::Result<bool> {
        self.owned.as_ref().unwrap().matches(path)
    }

    fn verify(&self) -> io::Result<()> {
        self.owned.as_ref().unwrap().verify()
    }

    pub(super) fn publish(&mut self, to: &Path) -> io::Result<()> {
        self.verify()?;
        publish_new(self.path(), to)?;
        // Never let the original name clean up a replacement after the move.
        let _ = self.owned.take().unwrap().keep();
        Ok(())
    }
}

#[derive(Clone)]
pub struct TempDir {
    pub p_path: PathBuf,
    workspace: Arc<Mutex<Workspace>>,
}

pub fn rv_temporary_in(parent: PathBuf) -> TaskFuture<Result<TempDir, String>> {
    Box::pin(worker(move || {
        let dir = Workspace::new(parent)?;
        Ok(TempDir {
            p_path: dir.path().to_owned(),
            workspace: Arc::new(Mutex::new(dir)),
        })
    }))
}

pub fn rv_temporary() -> TaskFuture<Result<TempDir, String>> {
    Box::pin(crate::fs::policy::rv_temporary())
}

use crate::fs_write::rustv::{self, rv__DirStep as Step};

impl Workspace {
    fn step(&mut self, action: Step) -> Result<Option<PathBuf>, String> {
        self.apply(action).map_err(|error| error.to_string())
    }

    fn apply(&mut self, action: Step) -> io::Result<Option<PathBuf>> {
        match action {
            Step::v_Verify => self.verify()?,
            Step::v_Keep => return Ok(Some(self.owned.take().unwrap().keep())),
            Step::v_Discard => self.owned.take().unwrap().close()?,
            Step::v_Publish(path) => self.publish(&destination(path)?)?,
        }
        Ok(None)
    }
}

impl TempDir {
    fn locked<T: Send + 'static>(
        self,
        action: impl FnOnce(bool, &mut Workspace) -> Result<T, String> + Send + 'static,
    ) -> TaskFuture<Result<T, String>> {
        Box::pin(worker(move || {
            let mut dir = self
                .workspace
                .lock()
                .map_err(|_| "temporary directory unavailable")?;
            action(dir.owned.is_some(), &mut dir)
        }))
    }
}

pub fn rv_keep_dir(dir: TempDir) -> TaskFuture<Result<PathBuf, String>> {
    dir.locked(|live, dir| rustv::rv_keep_dir(live, |step| dir.step(step)))
}

pub fn rv_discard_dir(dir: TempDir) -> TaskFuture<Result<(), String>> {
    dir.locked(|live, dir| rustv::rv_discard_dir(live, |step| dir.step(step)))
}

pub fn rv_publish_dir(dir: TempDir, path: PathBuf) -> TaskFuture<Result<(), String>> {
    dir.locked(move |live, dir| rustv::rv_publish_dir(live, path, |step| dir.step(step)))
}

// Preserve the single-use callback ABI for native callers.
struct Build<F>(Option<F>);

impl<F: AsyncFnOnce(PathBuf) -> Result<(), String>> rustv_std::RvAction<(PathBuf,), Result<(), String>> for Build<F> {
    async fn rv_invoke(&mut self, (path,): (PathBuf,)) -> Result<(), String> {
        self.0.take().expect("one directory callback")(path).await
    }
}

pub async fn rv_build_dir(
    path: PathBuf,
    build: impl AsyncFnOnce(PathBuf) -> Result<(), String>,
) -> Result<(), String> {
    crate::fs::policy::rv_build_dir(path, Build(Some(build))).await
}
