use std::{io, path::Path};

#[cfg(unix)]
use std::{ffi::CString, os::unix::ffi::OsStrExt};

#[cfg(unix)]
#[link(name = "rvstat", kind = "static")]
unsafe extern "C" {
    fn rustv_statvfs(path: *const std::ffi::c_char, out: *mut u64) -> std::ffi::c_int;
}

#[cfg(unix)]
pub fn statvfs(path: &Path) -> io::Result<[u64; 7]> {
    let name = CString::new(path.as_os_str().as_bytes())?;
    let mut out = [0; 7];
    // Both buffers live through this synchronous call. The shim writes exactly
    // seven uint64_t values on success and retains neither pointer.
    let errno = unsafe { rustv_statvfs(name.as_ptr(), out.as_mut_ptr()) };
    if errno == 0 {
        Ok(out)
    } else {
        Err(io::Error::from_raw_os_error(errno))
    }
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
