// SPDX-License-Identifier: GPL-3.0-only
#[cfg(windows)]
use std::{io, path::Path};

#[cfg(target_os = "linux")]
pub mod attributes;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{filesystem_type, open_at};
#[cfg(all(unix, not(target_os = "linux")))]
mod open;
#[cfg(all(unix, not(target_os = "linux")))]
pub use open::open_at;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod space;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use space::query as statvfs;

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
pub fn disk_free_space(path: &Path) -> io::Result<(u64, u64, u64)> {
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
    Ok((available, total, free))
}
