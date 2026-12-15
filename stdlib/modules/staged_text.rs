// SPDX-License-Identifier: GPL-3.0-only
//! Prepare a private replacement before doing other work that depends on it.
use super::{
    file_stamp::{metadata_stamp, FileStamp},
    fs::read_limited_vec,
    fs_directory::link,
    output_file,
    stamped_read::with_file,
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
        Ok(meta) if meta.is_file() && !link(&meta) && Some(&metadata_stamp(&meta)?) == expected => {
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound && expected.is_none() => Ok(()),
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("cannot inspect {}: {e}", path.display()))
        }
        _ => Err(format!("{} changed before publication", path.display())),
    }
}

fn prepare(
    destination: PathBuf,
    text: &str,
    expected: Option<FileStamp>,
    mode: Option<u32>,
) -> Result<Pending, String> {
    let parent = destination.parent().ok_or("missing output directory")?;
    verify(&destination, expected.as_ref())?;
    let mut file = output_file::temporary(parent, 0o600).map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("cannot stage {}: {e}", destination.display()))?;
    #[cfg(unix)]
    if let Some(bits) = mode {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(bits))
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(unix))]
    let _ = mode;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    let staged = metadata_stamp(&file.as_file().metadata().map_err(|e| e.to_string())?)?;
    Ok(Pending {
        file,
        staged,
        destination,
        expected,
    })
}

pub fn rv_stage_text(
    destination: PathBuf,
    text: String,
    expected: Option<FileStamp>,
) -> TaskFuture<Result<StagedText, String>> {
    Box::pin(worker(move || {
        let path = std::path::absolute(destination).map_err(|e| e.to_string())?;
        let pending = prepare(path, &text, expected, None)?;
        Ok(StagedText(Arc::new(Mutex::new(Some(pending)))))
    }))
}

// Hold this only across the final check and rename, never across a callback,
// an await or a blocking lock owned by the caller. Other processes and
// writers outside this API still need their own coordination.
static COMMIT: Mutex<()> = Mutex::new(());

fn commit(pending: Pending, original: Option<&str>) -> Result<(), String> {
    let Pending {
        file,
        staged,
        destination,
        expected,
    } = pending;
    #[cfg(unix)]
    let directory = fs::File::open(destination.parent().ok_or("missing output directory")?)
        .map_err(|e| e.to_string())?;
    {
        let _guard = COMMIT.lock().map_err(|_| "file publication unavailable")?;
        verify(file.path(), Some(&staged))?;
        if let Some(stamp) = &expected {
            verify(&destination, Some(stamp))?;
            if let Some(text) = original {
                verify_text(&destination, stamp, text)?;
            }
            file.persist(&destination)
        } else {
            file.persist_noclobber(&destination)
        }
        .map_err(|e| format!("cannot publish {}: {e}", destination.display()))?;
    }
    #[cfg(unix)]
    directory.sync_all().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn rv_publish_staged(handle: StagedText) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let pending = handle
            .0
            .lock()
            .map_err(|_| "staged output unavailable")?
            .take()
            .ok_or("staged output already consumed")?;
        commit(pending, None)
    }))
}

struct Snapshot {
    stamp: Option<FileStamp>,
    text: Option<String>,
    mode: Option<u32>,
}

fn snapshot(path: &Path, maximum: u64) -> Result<Snapshot, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !link(&meta) => meta,
        Ok(_) => return Err(format!("{} is not a regular file", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(Snapshot {
                stamp: None,
                text: None,
                mode: None,
            })
        }
        Err(e) => return Err(e.to_string()),
    };
    let stamp = metadata_stamp(&metadata)?;
    if stamp.p_size > maximum {
        return Err("file exceeds size limit".into());
    }
    let bytes = with_file(path, &stamp, |file| read_limited_vec(file, maximum))?;
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    let mode = {
        use std::os::unix::fs::PermissionsExt;
        Some(metadata.permissions().mode() & 0o777)
    };
    #[cfg(not(unix))]
    let mode = None;
    Ok(Snapshot {
        stamp: Some(stamp),
        text: Some(text),
        mode,
    })
}

fn verify_text(path: &Path, stamp: &FileStamp, text: &str) -> Result<(), String> {
    // Equal sizes and coarse timestamps can still hide different bytes.
    with_file(path, stamp, |file| {
        use std::io::Read;
        let mut buffer = [0; 8192];
        for chunk in text.as_bytes().chunks(buffer.len()) {
            let part = &mut buffer[..chunk.len()];
            if file.read_exact(part).is_err() || part != chunk {
                return Err(format!("{} changed before publication", path.display()));
            }
        }
        Ok(())
    })
}

pub async fn rv_update_text(
    path: PathBuf,
    maximum: u64,
    transform: impl AsyncFnOnce(Option<String>) -> Result<String, String>,
) -> Result<bool, String> {
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    let source = path.clone();
    let initial = worker(move || snapshot(&source, maximum)).await?;
    let replacement = transform(initial.text.clone()).await?;
    if replacement.len() as u64 > maximum {
        return Err("replacement exceeds size limit".into());
    }
    worker(move || {
        if initial.text.as_ref() == Some(&replacement) {
            let _guard = COMMIT.lock().map_err(|_| "file publication unavailable")?;
            if let Some(stamp) = &initial.stamp {
                verify(&path, Some(stamp))?;
                verify_text(&path, stamp, &replacement)?;
            }
            return Ok(false);
        }
        let pending = prepare(path, &replacement, initial.stamp, initial.mode)?;
        commit(pending, initial.text.as_deref())?;
        Ok(true)
    })
    .await
}
