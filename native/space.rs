// SPDX-License-Identifier: GPL-3.0-only
//! Native capacity record prefix. The OS can write a longer record,
// so reserve the full buffer checked in tests/programs/runtime/space_layout.c.
use std::{
    ffi::{c_char, c_int, c_ulong, CString},
    io,
    mem::MaybeUninit,
    os::unix::ffi::OsStrExt,
    path::Path,
};

#[cfg(target_os = "macos")]
type Count = u32;
#[cfg(target_os = "linux")]
type Count = u64;

#[repr(C, align(16))]
struct Capacity {
    block: c_ulong,
    fragment: c_ulong,
    counts: [Count; 6],
    rest: [u8; 224],
}

unsafe extern "C" {
    #[cfg_attr(
        all(
            target_os = "linux",
            target_pointer_width = "32",
            any(target_env = "gnu", target_env = "uclibc")
        ),
        link_name = "statvfs64"
    )]
    fn statvfs(name: *const c_char, output: *mut Capacity) -> c_int;
}

/// Query the resolved filesystem without interpreting native paths as UTF-8.
pub fn query(path: &Path) -> io::Result<(u64, u64, [u64; 6])> {
    let name = CString::new(path.as_os_str().as_bytes())?;
    let mut storage = MaybeUninit::<Capacity>::uninit();
    let out = storage.as_mut_ptr();
    // SAFETY: the path stays terminated for the call, and the aligned
    // buffer covers the platform structure. Only read the first eight
    // initialized fields after success, leaving the opaque tail alone.
    let (block, fragment, counts) = unsafe {
        if statvfs(name.as_ptr(), out) != 0 {
            return Err(io::Error::last_os_error());
        }
        ((*out).block, (*out).fragment, (*out).counts)
    };
    Ok((block.into(), fragment.into(), counts.map(u64::from)))
}
