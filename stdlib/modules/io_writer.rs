// SPDX-License-Identifier: GPL-3.0-only
//! Atomic output in the destination directory. Dropping all handles or a
//! failed write discards a staged file. Only commit can replace the target.
use rustv_std::{prelude::TaskFuture, worker};
use std::fs::{self, File, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tempfile::NamedTempFile;

struct Staged {
    target: PathBuf,
    temp: NamedTempFile,
    permissions: Option<Permissions>,
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

impl Staged {
    fn begin(target: PathBuf) -> Result<Self, String> {
        let permissions = match fs::symlink_metadata(&target) {
            Ok(meta) if !meta.is_file() => {
                return Err(format!(
                    "refusing to replace a non-regular file: {}",
                    target.display()
                ));
            }
            Ok(meta) => {
                #[cfg(unix)]
                let permissions = {
                    use std::os::unix::fs::PermissionsExt;
                    Permissions::from_mode(meta.permissions().mode() & 0o777)
                };
                #[cfg(not(unix))]
                let permissions = meta.permissions();
                Some(permissions)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        let temp =
            crate::output_file::temporary(parent(&target), 0o600).map_err(|e| e.to_string())?;
        Ok(Self {
            target,
            temp,
            permissions,
        })
    }

    fn commit(mut self) -> Result<(), String> {
        self.temp.flush().map_err(|e| e.to_string())?;
        if let Some(mode) = self.permissions {
            self.temp
                .as_file()
                .set_permissions(mode)
                .map_err(|e| e.to_string())?;
        }
        self.temp.as_file().sync_all().map_err(|e| e.to_string())?;
        self.temp.persist(&self.target).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        File::open(parent(&self.target))
            .and_then(|dir| dir.sync_all())
            .map_err(|e| format!("file replaced but directory sync failed: {e}"))?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct Writer(Option<Arc<Mutex<Option<Staged>>>>);

impl Writer {
    pub(crate) fn with_writer<T>(
        &self,
        f: impl FnOnce(&mut dyn Write) -> Result<T, String>,
    ) -> Result<T, String> {
        if let Some(state) = &self.0 {
            let mut guard = state.lock().map_err(|e| e.to_string())?;
            let staged = guard.as_mut().ok_or("output already closed")?;
            let result = f(&mut staged.temp);
            if result.is_err() {
                // No copy of a failed output may publish a partial file.
                guard.take();
            }
            result
        } else {
            f(&mut io::stdout())
        }
    }

    fn close(&self, publish: bool) -> Result<(), String> {
        if let Some(state) = &self.0 {
            let staged = state
                .lock()
                .map_err(|e| e.to_string())?
                .take()
                .ok_or("output already closed")?;
            if publish {
                staged.commit()?;
            }
        } else if publish {
            io::stdout().flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

pub async fn rv_stdout() -> Writer {
    Writer(None)
}

pub fn rv_stage(file: PathBuf) -> TaskFuture<Result<Writer, String>> {
    Box::pin(worker(move || {
        let staged = Staged::begin(file)?;
        Ok(Writer(Some(Arc::new(Mutex::new(Some(staged))))))
    }))
}

pub fn rv_write(output: Writer, data: Arc<[u8]>) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        output.with_writer(|out| out.write_all(&data).map_err(|e| e.to_string()))
    }))
}

pub fn rv_commit(output: Writer) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || output.close(true)))
}

pub fn rv_discard(output: Writer) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || output.close(false)))
}
