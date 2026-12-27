// SPDX-License-Identifier: GPL-3.0-only
//! Open native paths using the flags shared with the RustV identity checks.
use std::{env::consts, fs::File, io, os::unix::fs::OpenOptionsExt, path::Path};

#[allow(unused, nonstandard_style)]
mod policy {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unix_open.rs"));
}

/// Configure a writer or lock to reject a link in the final component.
pub fn nofollow() -> io::Result<i32> {
    policy::rv__unix_open(consts::OS.into(), consts::ARCH.into())
        .map(|bits| bits.p_nofollow as i32)
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// Also prevent a substituted pipe from blocking the open before inspection.
pub fn sample_flags() -> io::Result<i32> {
    policy::rv__unix_sample_flags(consts::OS.into(), consts::ARCH.into())
        .map(|bits| bits as i32)
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// Check the returned handle's type before reading from it.
pub fn open_sample(path: &Path) -> io::Result<File> {
    File::options().read(true).custom_flags(sample_flags()?).open(path)
}

#[cfg(target_os = "linux")]
fn folder_flags() -> io::Result<u32> {
    policy::rv__linux_folder_flags(consts::ARCH.into())
        .map(|bits| bits as u32)
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// Open a directory suitable for locking or relative lookup.
#[cfg(target_os = "linux")]
pub fn open_folder(path: &Path) -> io::Result<File> {
    File::options().read(true).custom_flags(folder_flags()? as i32).open(path)
}

/// Check a single native path component without converting to text.
pub fn child_name(name: &std::ffi::OsStr) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let bytes = name.as_bytes();
    policy::rv__unix_child(bytes.len() as u64, |i| bytes[i as usize].into())
}

/// Descend by one component, keeping the current parent open throughout.
#[cfg(target_os = "linux")]
pub fn open_child_folder(parent: &File, name: &std::ffi::OsStr) -> io::Result<File> {
    if !child_name(name) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    rustv_sys::open_at(parent, name, folder_flags()?)
}

/// Open a watch descriptor with close-on-exec and nonblocking reads.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn event_flags() -> io::Result<i32> {
    policy::rv__linux_event_flags(consts::ARCH.into())
        .map(|bits| bits as i32)
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}
