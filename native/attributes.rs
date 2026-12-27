// SPDX-License-Identifier: GPL-3.0-only
//! Linux extended attributes on an already open file.
use std::{
    ffi::{c_char, c_int, c_void, CStr},
    fs::File,
    io,
    os::fd::AsRawFd,
};

unsafe extern "C" {
    fn fgetxattr(fd: c_int, name: *const c_char, value: *mut c_void, size: usize) -> isize;
    fn fsetxattr(
        fd: c_int,
        name: *const c_char,
        value: *const c_void,
        size: usize,
        flags: c_int,
    ) -> c_int;
}

/// Return the byte count from the descriptor or the original OS error.
pub fn read(file: &File, name: &CStr, output: &mut [u8]) -> io::Result<usize> {
    // SAFETY: the descriptor and terminated name remain live. The
    // writable slice has exactly the size supplied to the kernel.
    let count = unsafe {
        fgetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            output.as_mut_ptr().cast(),
            output.len(),
        )
    };
    if count < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(count as usize)
    }
}

/// Use flags zero to create or replace the named attribute.
pub fn write(file: &File, name: &CStr, data: &[u8]) -> io::Result<()> {
    // SAFETY: the descriptor, name and input buffer remain live until
    // the synchronous operation returns.
    let status = unsafe {
        fsetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            data.as_ptr().cast(),
            data.len(),
            0,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
