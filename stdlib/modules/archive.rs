//! A deterministic streaming tar.zst writer. Publish only after completion.
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs::File,
    io::{self, Cursor},
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
};
use tempfile::NamedTempFile;

struct Output {
    builder: tar::Builder<zstd::stream::write::Encoder<'static, NamedTempFile>>,
    destination: PathBuf,
}
#[derive(Clone)]
pub struct Writer(Arc<Mutex<Option<Output>>>);

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub fn rv_create(destination: PathBuf) -> TaskFuture<Result<Writer, String>> {
    rv_create_with_mode(destination, 0o600)
}

pub fn rv_create_with_mode(destination: PathBuf, mode: u64) -> TaskFuture<Result<Writer, String>> {
    Box::pin(worker(move || {
        if destination.file_name().is_none() {
            return Err("archive output must name a file".into());
        }
        let dir = parent(&destination);
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = super::output_file::temporary(dir, mode).map_err(|e| e.to_string())?;
        let encoder = zstd::stream::write::Encoder::new(tmp, 3).map_err(|e| e.to_string())?;
        Ok(Writer(Arc::new(Mutex::new(Some(Output {
            builder: tar::Builder::new(encoder),
            destination,
        })))))
    }))
}

impl Writer {
    fn append(
        &self,
        name: &str,
        write: impl FnOnce(
            &mut tar::Builder<zstd::stream::write::Encoder<'static, NamedTempFile>>,
            tar::Header,
        ) -> io::Result<()>,
    ) -> Result<(), String> {
        let mut slot = self.0.lock().map_err(|_| "archive unavailable")?;
        let output = slot.as_mut().ok_or("archive already closed")?;
        let mut header = tar::Header::new_gnu();
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(0);
        let result = if name.is_empty()
            || !Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a relative archive member",
            ))
        } else {
            write(&mut output.builder, header)
        };
        if result.is_err() {
            slot.take();
        }
        result.map_err(|e| format!("cannot append {name}: {e}"))
    }
}
pub fn rv_file(
    writer: Writer,
    name: String,
    data: Arc<[u8]>,
    mode: u64,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        writer.append(&name, |builder, mut header| {
            header.set_entry_type(tar::EntryType::Regular);
            header.set_mode((mode & 0o777) as u32);
            header.set_size(data.len() as u64);
            builder.append_data(&mut header, &name, Cursor::new(data))
        })
    }))
}
pub fn rv_link(writer: Writer, name: String, target: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        writer.append(&name, |builder, mut header| {
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_mode(0o777);
            header.set_size(0);
            builder.append_link(&mut header, &name, target)
        })
    }))
}
pub fn rv_finish(writer: Writer) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let output = writer
            .0
            .lock()
            .map_err(|_| "archive unavailable")?
            .take()
            .ok_or("archive already closed")?;
        let file = output
            .builder
            .into_inner()
            .and_then(|w| w.finish())
            .map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(&output.destination)
            .map_err(|e| e.to_string())?;
        #[cfg(unix)]
        File::open(parent(&output.destination))
            .and_then(|d| d.sync_all())
            .map_err(|e| e.to_string())?;
        Ok(())
    }))
}
