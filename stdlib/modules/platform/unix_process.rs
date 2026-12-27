// SPDX-License-Identifier: GPL-3.0-only
//! Unix process and descriptor operations. Keep the pre-exec calls free of
//! allocation and locking. Check the ABI against unix_process.c.
#[cfg(all(feature = "full", target_os = "linux"))]
use std::os::fd::AsRawFd;
use std::{
    ffi::{c_char, c_int, CStr},
    io,
};

unsafe extern "C" {
    fn geteuid() -> u32;
    fn gethostname(name: *mut c_char, len: usize) -> c_int;
    fn setsid() -> c_int;
    #[cfg(all(feature = "full", target_os = "linux"))]
    fn getegid() -> u32;
    #[cfg(all(feature = "full", target_os = "linux"))]
    fn fcntl(fd: c_int, op: c_int, ...) -> c_int;
}

pub(super) fn user() -> u32 {
    // SAFETY: geteuid has no parameters and always returns the effective UID.
    unsafe { geteuid() }
}

#[cfg(all(feature = "full", target_os = "linux"))]
pub(super) fn group() -> u32 {
    // SAFETY: getegid always returns the effective GID.
    unsafe { getegid() }
}

pub(super) fn hostname() -> Option<String> {
    let mut name = [0u8; 1024];
    // SAFETY: gethostname takes the byte capacity of the writable buffer.
    if unsafe { gethostname(name.as_mut_ptr().cast(), name.len()) } != 0 {
        return None;
    }
    let name = CStr::from_bytes_until_nul(&name).ok()?;
    Some(name.to_string_lossy().into_owned())
}

pub(super) fn new_session() -> io::Result<()> {
    // SAFETY: setsid has no pointer arguments and is async-signal-safe.
    if unsafe { setsid() } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(all(feature = "full", target_os = "linux"))]
pub(super) fn inherit(file: &std::fs::File) -> io::Result<()> {
    const F_SETFD: c_int = 2;
    // SAFETY: only called in the child. F_SETFD takes an integer argument
    // and the inherited file is still live in the pre-exec closure.
    if unsafe { fcntl(file.as_raw_fd(), F_SETFD, 0 as c_int) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
