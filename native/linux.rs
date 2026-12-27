// SPDX-License-Identifier: GPL-3.0-only
//! Linux descriptor operations shared with the portable pressure reader.
//! Offline Linux extensions also compile this module as a crate root.
use std::{ffi::c_int, fs::File, io, mem::MaybeUninit, os::fd::AsRawFd};

#[path = "open.rs"]
mod open;
pub use open::open_at;

// f_type is first. S390 uses a 32-bit field even on 64-bit hosts.
// GNU x32 uses the kernel's 64-bit field despite its 32-bit pointers.
#[cfg(target_arch = "s390x")]
type FsWord = u32;
#[cfg(all(target_arch = "x86_64", target_env = "gnu"))]
type FsWord = u64;
#[cfg(not(any(target_arch = "s390x", all(target_arch = "x86_64", target_env = "gnu"))))]
type FsWord = std::ffi::c_ulong;

// Only read the initialized prefix. Check capacity, alignment and field
// width against the native headers in tests/programs/packages/pressure_linux.c.
#[repr(C, align(16))]
struct StatFs([u8; 256]);

unsafe extern "C" {
    #[cfg_attr(
        all(target_env = "gnu", target_pointer_width = "32"),
        link_name = "fstatfs64"
    )]
    fn fstatfs(fd: c_int, out: *mut StatFs) -> c_int;
}

/// Return the filesystem identifier of an open file or directory.
pub fn filesystem_type(file: &File) -> io::Result<u64> {
    let mut data = MaybeUninit::<StatFs>::uninit();
    // SAFETY: the aligned storage covers the target record. A successful
    // call initializes the first field. Leave trailing bytes untouched.
    unsafe {
        if fstatfs(file.as_raw_fd(), data.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(data.as_ptr().cast::<FsWord>().read() as u64)
    }
}
