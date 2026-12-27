// SPDX-License-Identifier: GPL-3.0-only
//! Relative Unix opens shared by scoped reads and the Linux pressure reader.
use std::{
    ffi::{c_char, c_int, CString, OsStr},
    fs::File,
    io,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::ffi::OsStrExt,
    },
};

unsafe extern "C" {
    #[cfg_attr(
        all(target_env = "gnu", target_pointer_width = "32"),
        link_name = "openat64"
    )]
    fn openat(dir: c_int, path: *const c_char, flags: c_int, ...) -> c_int;
}

/// Open relative to a live descriptor, preserving native path bytes.
pub fn open_at(directory: &File, name: &OsStr, flags: u32) -> io::Result<File> {
    let name = CString::new(name.as_bytes())?;
    // SAFETY: both the directory and terminated path are live through
    // the call. Always supply the variadic mode argument.
    let fd = unsafe { openat(directory.as_raw_fd(), name.as_ptr(), flags as c_int, 0u32) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat transferred a fresh descriptor to this caller.
    Ok(unsafe { File::from_raw_fd(fd) })
}
