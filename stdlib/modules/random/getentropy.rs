// SPDX-License-Identifier: GPL-3.0-only
use std::io;

pub fn fill(buffer: &mut [u8]) -> io::Result<()> {
    use std::ffi::c_void;
    unsafe extern "C" {
        fn getentropy(buffer: *mut c_void, length: usize) -> std::ffi::c_int;
    }
    for block in buffer.chunks_mut(256) {
        // SAFETY: getentropy fills at most 256 bytes synchronously.
        // The exclusive slice remains live for the entire call.
        if unsafe { getentropy(block.as_mut_ptr().cast(), block.len()) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
