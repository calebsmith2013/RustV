// SPDX-License-Identifier: GPL-3.0-only
//! Native operations used by the temporary file guard. RustV selects
//! target constants before either Linux system call.
use std::io;

#[cfg(any(target_os = "linux", target_os = "android"))]
use {
    crate::id,
    std::{env::consts::ARCH, ffi::c_long},
};
#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe extern "C" {
    fn syscall(number: c_long, ...) -> c_long;
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn calls() -> io::Result<id::rv__LinuxCalls> {
    id::rv__linux_calls(ARCH.to_owned(), cfg!(target_pointer_width = "32"))
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) fn random(buffer: &mut [u8]) -> io::Result<()> {
    use std::io::Read;
    struct Kernel(c_long);
    impl Read for Kernel {
        fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
            // SAFETY: getrandom writes at most dst.len() bytes. Zero flags
            // wait for initialization and never select a weaker source.
            let count = unsafe { syscall(self.0, dst.as_mut_ptr(), dst.len(), 0u32) };
            if count < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(count as usize)
        }
    }
    Kernel(calls()?.p_random as c_long).read_exact(buffer)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) fn publish(source: &std::path::Path, destination: &std::path::Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};

    let from = CString::new(source.as_os_str().as_bytes())?;
    let to = CString::new(destination.as_os_str().as_bytes())?;
    #[cfg(target_os = "linux")]
    let result = {
        const AT_FDCWD: c_long = -100;
        const RENAME_NOREPLACE: u32 = 1;
        let number = calls()?.p_rename as c_long;
        // SAFETY: renameat2 borrows both NUL-terminated names and resolves
        // relative paths from AT_FDCWD. Refuse replacement in the kernel.
        unsafe {
            syscall(
                number,
                AT_FDCWD,
                from.as_ptr(),
                AT_FDCWD,
                to.as_ptr(),
                RENAME_NOREPLACE,
            )
        }
    };
    #[cfg(target_os = "macos")]
    let result = {
        use std::ffi::c_char;
        const RENAME_EXCL: u32 = 4;
        unsafe extern "C" {
            fn renamex_np(from: *const c_char, to: *const c_char, flags: u32) -> i32;
        }
        // SAFETY: both names stay live and NUL-terminated for renamex_np.
        unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) }
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
