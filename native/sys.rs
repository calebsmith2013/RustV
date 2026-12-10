use std::{ffi::CString, io, os::unix::ffi::OsStrExt, path::Path};

#[link(name = "rvstat", kind = "static")]
unsafe extern "C" {
    fn rustv_statvfs(path: *const std::ffi::c_char, out: *mut u64) -> std::ffi::c_int;
}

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
