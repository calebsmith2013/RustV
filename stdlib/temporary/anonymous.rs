// SPDX-License-Identifier: GPL-3.0-only
use super::{id, io, Arc, Entry, File, Path};

/// A private, seekable file for passing data to a child process.
pub fn anonymous() -> io::Result<File> {
    anonymous_in(&std::env::temp_dir())
}

pub(super) fn anonymous_in(parent: &Path) -> io::Result<File> {
    let file = id::rv_anonymous(
        parent.to_owned(),
        cfg!(windows),
        |parent| unnamed(&parent).map_err(|e| e.to_string()),
        |parent| staged(&parent).map_err(|e| e.to_string()),
    )
    .map_err(io::Error::other)?;
    Arc::try_unwrap(file).map_err(|_| io::Error::other("shared temporary file handle"))
}

#[cfg(target_os = "linux")]
fn unnamed(parent: &Path) -> io::Result<Option<Arc<File>>> {
    use std::{env::consts::ARCH, os::unix::fs::OpenOptionsExt};
    let policy = id::rv__linux_temp(ARCH.to_owned()).ok_or(io::ErrorKind::Unsupported)?;
    match File::options()
        .read(true)
        .write(true)
        .mode(0o600)
        .custom_flags(policy.p_flags as i32)
        .open(parent)
    {
        Ok(file) => Ok(Some(Arc::new(file))),
        Err(error) => {
            let code = error.raw_os_error().unwrap_or_default();
            if id::rv__unnamed_fallback(policy, code as u64) {
                Ok(None)
            } else {
                Err(error)
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn unnamed(_: &Path) -> io::Result<Option<Arc<File>>> {
    Ok(None)
}

pub(super) fn staged(parent: &Path) -> io::Result<id::rv_Temporary> {
    #[cfg(windows)]
    let mut entry = {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_ATTRIBUTE_TEMPORARY: u32 = 0x100;
        const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
        Entry::create(parent, ".tmp", "", false, |name| {
            File::options()
                .read(true)
                .write(true)
                .create_new(true)
                .share_mode(0)
                .attributes(FILE_ATTRIBUTE_TEMPORARY)
                .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
                .open(name)
                .map(Some)
        })?
    };
    #[cfg(not(windows))]
    let mut entry = Entry::file(parent)?;
    // The RustV caller now owns the cleanup decision.
    Ok(entry.0.take().unwrap())
}
