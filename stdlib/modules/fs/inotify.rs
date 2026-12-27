// SPDX-License-Identifier: GPL-3.0-only
//! File descriptor operations for Linux and Android. The watch mask and
//! classification of installation errors live in core/fs/inotify.rv.
use std::{
    ffi::{c_char, c_int, CString},
    fs::File,
    io,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::ffi::OsStrExt,
    },
    path::Path,
};

unsafe extern "C" {
    fn inotify_init1(flags: c_int) -> c_int;
    fn inotify_add_watch(fd: c_int, name: *const c_char, mask: u32) -> c_int;
    fn inotify_rm_watch(fd: c_int, id: c_int) -> c_int;
}

pub(super) fn open() -> io::Result<File> {
    let flags = rustv_std::unix::event_flags()?;
    // SAFETY: inotify_init1 takes only the two descriptor flags.
    let fd = unsafe { inotify_init1(flags) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful call transfers a fresh descriptor to the caller.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(super) fn attach(file: &File, path: &Path, mask: u32) -> io::Result<u64> {
    let name = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: both the inotify descriptor and the native NUL-terminated
    // path are live for the call. The kernel does not retain the pointer.
    let id = unsafe { inotify_add_watch(file.as_raw_fd(), name.as_ptr(), mask) };
    if id < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(id as u64)
}

pub(super) fn detach(file: &File, id: u64) {
    // SAFETY: the file remains open, and the kernel may have already
    // detached the watch when the watched object disappeared.
    if let Ok(id) = c_int::try_from(id) {
        unsafe {
            inotify_rm_watch(file.as_raw_fd(), id);
        }
    }
}
