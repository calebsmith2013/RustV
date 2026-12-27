// SPDX-License-Identifier: GPL-3.0-only
//! Platform calls for native random values. No seeded or time-based fallback.
#[cfg(not(target_os = "macos"))]
use std::io;

#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) fn fill(buffer: &mut [u8]) -> io::Result<()> {
    use rustix::rand::{getrandom, GetRandomFlags};
    use std::io::Read;

    struct Kernel;
    impl Read for Kernel {
        fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
            Ok(getrandom(dst, GetRandomFlags::empty())?)
        }
    }
    // Large requests can be interrupted after a partial read.
    Kernel.read_exact(buffer)
}

#[cfg(target_os = "macos")]
#[path = "getentropy.rs"]
mod getentropy;
#[cfg(target_os = "macos")]
pub(crate) use getentropy::fill;

#[cfg(windows)]
pub(crate) fn fill(buffer: &mut [u8]) -> io::Result<()> {
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(provider: *mut std::ffi::c_void, data: *mut u8, size: u32, flags: u32) -> i32;
    }
    let size = u32::try_from(buffer.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: the preferred system provider takes a null algorithm
    // handle. The slice provides exactly size writable bytes.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buffer.as_mut_ptr(),
            size,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(io::Error::other(format!(
            "BCryptGenRandom status {status:#x}"
        )));
    }
    Ok(())
}

#[cfg(all(
    unix,
    not(any(target_os = "linux", target_os = "android", target_os = "macos"))
))]
pub(crate) fn fill(buffer: &mut [u8]) -> io::Result<()> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")?.read_exact(buffer)
}
