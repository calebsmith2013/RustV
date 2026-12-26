// SPDX-License-Identifier: GPL-3.0-only
//! Prepare a private replacement before doing other work that depends on it.
use super::{
    file_stamp::{metadata_stamp, FileStamp},
    fs::read_limited_vec,
    fs_directory::link,
    fs_write::rustv,
    output_file,
    stamped_read::with_file,
};
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

struct Pending {
    file: rustv_temp::NamedFile,
    staged: FileStamp,
    destination: PathBuf,
    expected: Option<FileStamp>,
}

/// Copies share a single pending publication. Dropping the last unpublished
/// handle cleans up the temporary file.
#[derive(Clone)]
pub struct StagedText(Arc<Mutex<Option<Pending>>>);

fn verify(path: &Path, expected: Option<&FileStamp>) -> Result<(), String> {
    let observed = match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(
            meta.is_file() && !link(&meta) && Some(&metadata_stamp(&meta)?) == expected,
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    };
    rustv::rv__version(path.to_owned(), expected.is_some(), observed)
}

fn prepare(
    destination: PathBuf,
    text: &str,
    expected: Option<FileStamp>,
    mode: Option<u64>,
) -> Result<Pending, String> {
    let mut output = None;
    rustv::rv_stage_text(
        destination.clone(),
        mode,
        || verify(&destination, expected.as_ref()),
        |parent, initial, _retained| {
            let mut file = output_file::temporary(&parent, initial).map_err(|e| e.to_string())?;
            crate::io::write_buffer(&mut file, text.as_bytes())
                .map_err(|e| format!("cannot stage {}: {e}", destination.display()))?;
            #[cfg(unix)]
            if let Some(bits) = _retained {
                use std::os::unix::fs::PermissionsExt;
                file.as_file()
                    .set_permissions(fs::Permissions::from_mode(bits as u32))
                    .map_err(|e| e.to_string())?;
            }
            file.as_file().sync_all().map_err(|e| e.to_string())?;
            output = Some(file);
            Ok(())
        },
    )?;
    let file = output.expect("staged output");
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
        let staged_path = file.path().to_owned();
        let mut output = Some(file);
        rustv::rv_publish_staged(
            expected.is_some(),
            original.is_some(),
            || verify(&staged_path, Some(&staged)),
            || verify(&destination, expected.as_ref()),
            || verify_text(&destination, expected.as_ref().unwrap(), original.unwrap()),
            |replace| {
                let file = output.take().expect("single staged publication");
                if replace {
                    file.persist(&destination)
                } else {
                    file.persist_noclobber(&destination)
                }
                .map_err(|e| format!("cannot publish {}: {e}", destination.display()))?;
                Ok(())
            },
        )?;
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
    mode: Option<u64>,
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
        Some(u64::from(metadata.permissions().mode()))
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
        let mut buffer = [0; 8192];
        for chunk in text.as_bytes().chunks(buffer.len()) {
            let part = &mut buffer[..chunk.len()];
            if crate::io::fill_input(file, part, false).is_err() || part != chunk {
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
    worker(move || {
        rustv::rv_update_text(
            replacement.len() as u64,
            maximum,
            initial.text.as_ref() == Some(&replacement),
            || {
                let _guard = COMMIT.lock().map_err(|_| "file publication unavailable")?;
                let stamp = initial.stamp.as_ref().expect("existing text");
                verify(&path, Some(stamp))?;
                verify_text(&path, stamp, &replacement)
            },
            || {
                let pending = prepare(path.clone(), &replacement, initial.stamp.clone(), initial.mode)?;
                commit(pending, initial.text.as_deref())
            },
        )
    })
    .await
}
