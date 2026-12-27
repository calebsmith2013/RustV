// SPDX-License-Identifier: GPL-3.0-only
use std::{io, path::Path};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{filesystem_type, open_at};

#[cfg(unix)]
use std::{ffi::CString, os::unix::ffi::OsStrExt};

// Use the SDK's existing Unix ABI binding. Preserve the path bytes and
// the distinction between free counters and those available to this user.
#[cfg(unix)]
pub fn statvfs(path: &Path) -> io::Result<[u64; 7]> {
    let name = CString::new(path.as_os_str().as_bytes())?;
    let stats = rustix::fs::statvfs(name.as_c_str())?;
    Ok([
        stats.f_frsize, stats.f_blocks, stats.f_bfree, stats.f_bavail,
        stats.f_files, stats.f_ffree, stats.f_favail,
    ])
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDiskFreeSpaceExW(
        directory: *const u16,
        available: *mut u64,
        total: *mut u64,
        free: *mut u64,
    ) -> i32;
}

#[cfg(windows)]
pub fn statvfs(path: &Path) -> io::Result<[u64; 7]> {
    use std::os::windows::ffi::OsStrExt;

    // The Win32 call accepts directories. Resolve file symlinks before
    // selecting their containing volume, including UNC and verbatim paths.
    let mut directory = std::fs::canonicalize(path)?;
    if !std::fs::metadata(&directory)?.is_dir() {
        directory.pop();
    }
    let mut wide: Vec<u16> = directory.as_os_str().encode_wide().collect();
    if wide.last() != Some(&(b'\\' as u16)) {
        wide.push(b'\\' as u16);
    }
    wide.push(0);
    let (mut available, mut total, mut free) = (0, 0, 0);
    // The NUL-terminated path and all output pointers live across the call.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok([1, total, free, available, 0, 0, 0])
}
