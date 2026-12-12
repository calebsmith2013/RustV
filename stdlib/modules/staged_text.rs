// SPDX-License-Identifier: GPL-3.0-only
//! Prepare a private replacement before doing other work that depends on it.
use super::{
    file_stamp::{metadata_stamp, FileStamp},
    output_file,
};
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

struct Pending {
    file: tempfile::NamedTempFile,
    staged: FileStamp,
    destination: PathBuf,
    expected: Option<FileStamp>,
}

/// Copies share a single pending publication. Dropping the last unpublished
/// handle cleans up the temporary file.
#[derive(Clone)]
pub struct StagedText(Arc<Mutex<Option<Pending>>>);

fn verify(path: &Path, expected: Option<&FileStamp>) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && Some(&metadata_stamp(&meta)?) == expected => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound && expected.is_none() => Ok(()),
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("cannot inspect {}: {e}", path.display()))
        }
        _ => Err(format!("{} changed before publication", path.display())),
    }
}

pub fn rv_stage_text(
    destination: PathBuf,
    text: String,
    expected: Option<FileStamp>,
) -> TaskFuture<Result<StagedText, String>> {
    Box::pin(worker(move || {
        let destination = std::path::absolute(destination).map_err(|e| e.to_string())?;
        let parent = destination.parent().ok_or("missing output directory")?;
        verify(&destination, expected.as_ref())?;
        let mut file = output_file::temporary(parent, 0o600).map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.as_file().sync_all())
            .map_err(|e| format!("cannot stage {}: {e}", destination.display()))?;
        let staged = metadata_stamp(&file.as_file().metadata().map_err(|e| e.to_string())?)?;
        Ok(StagedText(Arc::new(Mutex::new(Some(Pending {
            file,
            staged,
            destination,
            expected,
        })))))
    }))
}

pub fn rv_publish_staged(handle: StagedText) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let Pending {
            file,
            staged,
            destination,
            expected,
        } = handle
            .0
            .lock()
            .map_err(|_| "staged output unavailable")?
            .take()
            .ok_or("staged output already consumed")?;
        #[cfg(unix)]
        let directory = fs::File::open(destination.parent().ok_or("missing output directory")?)
            .map_err(|e| e.to_string())?;
        verify(file.path(), Some(&staged))?;
        if expected.is_some() {
            // This is an optimistic check. Writers replacing the same file
            // still need to coordinate with one another.
            verify(&destination, expected.as_ref())?;
            file.persist(&destination)
        } else {
            file.persist_noclobber(&destination)
        }
        .map_err(|e| format!("cannot publish {}: {e}", destination.display()))?;
        #[cfg(unix)]
        directory.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    }))
}
