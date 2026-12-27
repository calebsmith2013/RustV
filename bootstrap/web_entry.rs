// SPDX-License-Identifier: GPL-3.0-only
// The compiler puts all RustV items in the safe module below this bridge.
#[cfg(not(rustv_text_web))]
use rustv_web::lantern::web as runner;
#[cfg(rustv_text_web)]
use rustv_web::runner;
/// Allocate the next input region and return its offset in linear memory.
#[no_mangle]
pub extern "C" fn reserve(size: usize) -> *mut u8 {
    runner::reserve(size)
}
/// Start the compiled program with fresh options and return the first reply length.
#[no_mangle]
pub extern "C" fn start() -> usize {
    runner::start(application::rv_main(), cfg!(rustv_console))
}
/// Accept a page snapshot between game updates, independently of recorded input.
#[cfg(not(rustv_text_web))]
#[no_mangle]
pub extern "C" fn refresh_saves() -> bool {
    runner::refresh_saves()
}
/// Accept one frame of input and return the updated reply length.
#[cfg(not(rustv_text_web))]
#[no_mangle]
pub extern "C" fn step() -> usize {
    runner::step()
}
/// Locate the UTF-8 reply produced by the last start or step.
#[no_mangle]
pub extern "C" fn message() -> *const u8 {
    runner::message()
}
/// Locate the RGBA frame described by the latest reply.
#[cfg(not(rustv_text_web))]
#[no_mangle]
pub extern "C" fn pixels() -> *const u8 {
    runner::pixels()
}
/// Locate the bytes offered for download until the next input reservation.
#[no_mangle]
pub extern "C" fn file_bytes() -> *const u8 {
    runner::file_bytes()
}
/// Locate the audio block for the latest frame.
#[cfg(not(rustv_text_web))]
#[no_mangle]
pub extern "C" fn samples() -> *const f32 {
    runner::samples()
}
