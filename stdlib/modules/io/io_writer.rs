// SPDX-License-Identifier: GPL-3.0-only
//! Atomic output in the destination directory. Dropping all handles or a
//! failed write discards a staged file. Only commit can replace the target.
use super::{handle::Handle, publish::rustv};
use crate::{error::Error, task};
use rustv::rv__Step as Step;
use rustv::rv__Send as SendStep;
use rustv_std::{prelude::TaskFuture, worker};
use rustv_temp::NamedFile;
use std::fs::{self, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct Staged {
    target: PathBuf,
    temp: NamedFile,
    permissions: Option<Permissions>,
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

struct Target {
    path: PathBuf,
    permissions: Option<Permissions>,
}

impl Target {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            permissions: None,
        }
    }

    fn inspect(&mut self) -> Result<Option<(bool, u64)>, Error> {
        let metadata = match fs::symlink_metadata(&self.path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Error::native("inspect output", e)),
        };
        let permissions = metadata.permissions();
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            u64::from(permissions.mode())
        };
        #[cfg(not(unix))]
        let mode = 0;
        self.permissions = Some(permissions);
        Ok(Some((metadata.is_file(), mode)))
    }

    fn create(&mut self, initial: u64, mode: Option<u64>) -> Result<Writer, Error> {
        let temp = crate::output_file::temporary(parent(&self.path), initial)
            .map_err(|e| Error::native("stage output", e))?;
        let permissions = mode.and_then(|mode| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                Some(Permissions::from_mode(mode as u32))
            }
            #[cfg(not(unix))]
            {
                let _ = mode;
                self.permissions.take()
            }
        });
        let staged = Staged {
            target: std::mem::take(&mut self.path),
            temp,
            permissions,
        };
        Ok(Writer { p_file: Some(Handle::new(staged)) })
    }
}

pub type Writer = super::pipelines::rv_Writer;

impl Writer {
    pub(crate) fn with_writer<T>(
        &self,
        f: impl FnOnce(&mut dyn Write) -> Result<T, String>,
    ) -> Result<T, String> {
        if let Some(handle) = &self.p_file {
            let state = handle.state("output already closed")?;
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

    fn staged(state: &Handle<Staged>) -> Result<Staged, Error> {
        state
            .take()
            .map_err(|e| Error::failure("close output", "invalid_input", e))?
            .ok_or_else(|| Error::failure("close output", "closed", "output already closed"))
    }

    // Take ownership once. Every error drops any unpublished file here.
    // The destination remains available for directory sync after persist.
    fn operations(&self) -> impl FnMut(Step) -> Result<(), Error> + '_ {
        let mut file: Option<Staged> = None;
        let mut published = None;
        move |step| {
            match step {
                Step::v_Standard => io::stdout()
                    .flush()
                    .map_err(|e| Error::native("flush output", e))?,
                Step::v_Take => {
                    file = Some(Self::staged(self.p_file.as_ref().expect("staged writer"))?);
                }
                Step::v_Flush => file
                    .as_mut()
                    .expect("open output")
                    .temp
                    .flush()
                    .map_err(|e| Error::native("flush output", e))?,
                Step::v_Restore => {
                    let staged = file.as_mut().expect("open output");
                    if let Some(mode) = staged.permissions.take() {
                        staged
                            .temp
                            .as_file()
                            .set_permissions(mode)
                            .map_err(|e| Error::native("restore output permissions", e))?;
                    }
                }
                Step::v_Sync => file
                    .as_ref()
                    .expect("open output")
                    .temp
                    .as_file()
                    .sync_all()
                    .map_err(|e| Error::native("sync output", e))?,
                Step::v_Rename => {
                    let staged = file.take().expect("open output");
                    staged
                        .temp
                        .persist(&staged.target)
                        .map_err(|e| Error::native("replace output", e))?;
                    published = Some(staged.target);
                }
                Step::v_Directory => {
                    let target = published.take().expect("published output");
                    sync_directory(&target)?;
                }
            }
            Ok(())
        }
    }
}

fn sync_directory(_target: &Path) -> Result<(), Error> {
    #[cfg(unix)]
    fs::File::open(parent(_target))
        .and_then(|dir| dir.sync_all())
        .map_err(|e| {
            Error::system(
                "sync output directory",
                format!("file replaced but directory sync failed: {e}"),
                e,
            )
        })?;
    Ok(())
}

pub fn rv_stage(file: PathBuf) -> TaskFuture<Result<Writer, String>> {
    Box::pin(worker(move || {
        let mut target = Target::new(file);
        rustv::rv_stage(target.path.clone(), target.inspect(), |initial, mode| {
            target.create(initial, mode)
        })
    }))
}

pub fn rv_stage_detailed(file: PathBuf) -> TaskFuture<Result<Writer, Error>> {
    Box::pin(worker(move || {
        let mut target = Target::new(file);
        rustv::rv_stage_detailed(target.path.clone(), target.inspect(), |initial, mode| {
            target.create(initial, mode)
        })
    }))
}

mod blocks {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/io_output_blocks.rs"));
}
use blocks::send_once;
pub(crate) use blocks::write_buffer;

fn operations<'a>(
    out: &'a mut dyn Write,
    bytes: &'a [u8],
) -> impl FnMut(SendStep) -> Result<Option<u64>, String> + 'a {
    move |step| send_once(out, bytes, step).map_err(|e| e.to_string())
}

pub fn rv_write_bytes(value: Arc<[u8]>) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let mut out = io::stdout().lock();
        rustv::rv_write_bytes(value.len() as u64, operations(&mut out, &value))
    }))
}

pub fn rv_write_text(value: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let mut out = io::stdout().lock();
        write_message(&mut out, &value)
    }))
}

// Pipes and prompts must finish flushing before the next blocking read.
pub(crate) fn write_message(output: &mut dyn Write, value: &str) -> Result<(), String> {
    rustv::rv_write_text(value.len() as u64, operations(output, value.as_bytes()))
}

// A compound operation may already hold the writer lock. Feed its
// borrowed spans to the same synchronous RustV loop without relocking.
#[doc(hidden)]
pub fn write_span(output: &mut dyn Write, data: &[u8]) -> Result<(), String> {
    rustv::rv_write(data.len() as u64, operations(output, data))
}

#[doc(hidden)]
pub fn flush_stream(output: &mut dyn Write) -> Result<(), String> {
    rustv::rv_flush(operations(output, &[]))
}

pub fn rv_write(output: Writer, data: Arc<[u8]>) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        output.with_writer(|out| write_span(out, &data))
    }))
}

pub fn rv_flush(output: Writer) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        output.with_writer(flush_stream)
    }))
}

pub fn rv_commit(output: Writer) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        rustv::rv_commit(output.p_file.is_some(), output.operations())
    }))
}

pub fn rv_commit_detailed(output: Writer) -> TaskFuture<Result<(), Error>> {
    Box::pin(worker(move || {
        rustv::rv_commit_detailed(output.p_file.is_some(), output.operations())
    }))
}

pub fn rv_discard(output: Writer) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        rustv::rv_discard(output.p_file.is_some(), output.operations())
    }))
}

pub async fn rv_with_writer<T>(
    file: PathBuf,
    body: impl AsyncFnOnce(Writer) -> Result<T, String>,
) -> Result<T, String> {
    let mut call = super::handle::Loan {
        run: Some(body),
        result: None,
        lend: |owner: Writer, lifetime| Writer {
            p_file: owner.p_file.as_ref().map(|state| state.scoped(lifetime)),
        },
    };
    super::pipelines::rv_with_writer(file, &mut call).await?;
    Ok(call.result.expect("successful writer callback"))
}

pub fn rv_commit_until(
    output: Writer,
    token: task::Cancellation,
) -> TaskFuture<Result<bool, String>> {
    Box::pin(worker(move || {
        rustv::rv_commit_until(output.p_file.is_some(), || token.stopped(), output.operations())
    }))
}

pub fn rv_commit_until_detailed(
    output: Writer,
    token: task::Cancellation,
) -> TaskFuture<Result<bool, Error>> {
    Box::pin(worker(move || {
        rustv::rv_commit_until_detailed(output.p_file.is_some(), || token.stopped(), output.operations())
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_writes_preserve_original_errors_and_empty_writes() {
        struct Partial(usize, Option<i32>);
        impl Write for Partial {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => Err(io::ErrorKind::Interrupted.into()),
                    2 => {
                        assert_eq!(data, b"abc");
                        Ok(2)
                    }
                    _ => {
                        assert_eq!(data, b"c");
                        match self.1 {
                            Some(code) => Err(io::Error::from_raw_os_error(code)),
                            None => Ok(0),
                        }
                    }
                }
            }
            fn flush(&mut self) -> io::Result<()> {
                panic!("sync and publication belong to the caller")
            }
        }
        let mut output = Partial(0, Some(28));
        write_buffer(&mut output, b"").unwrap();
        assert_eq!(output.0, 0);
        assert_eq!(write_buffer(&mut output, b"abc").unwrap_err().raw_os_error(), Some(28));
        assert_eq!(output.0, 3);
        let error = write_buffer(&mut Partial(0, None), b"abc").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WriteZero);
    }

    // Borrow the original UTF-8 bytes even if an interruption follows
    // the first byte of a character. Flush only after the entire record.
    #[test]
    fn split_pipe_messages_resume_and_flush_in_order() {
        #[derive(Default)]
        struct Output {
            bytes: Vec<u8>,
            calls: usize,
            flushes: Vec<usize>,
        }
        impl Write for Output {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.calls += 1;
                if self.calls % 2 == 0 {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                self.bytes.push(bytes[0]);
                Ok(1)
            }
            fn flush(&mut self) -> io::Result<()> {
                self.flushes.push(self.bytes.len());
                Ok(())
            }
        }
        let mut out = Output::default();
        write_message(&mut out, "雪\n").unwrap();
        write_message(&mut out, "").unwrap();
        write_span(&mut out, b"ask").unwrap();
        write_message(&mut out, "\n").unwrap();
        assert_eq!(out.bytes, "雪\nask\n".as_bytes());
        assert_eq!(out.flushes, [4, 4, 8]);
    }
}
