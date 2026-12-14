// SPDX-License-Identifier: GPL-3.0-only
// The compiler puts all RustV items in the safe module below this bridge.
use rustv_web::lantern::web as runner;
#[no_mangle]
pub extern "C" fn reserve(size: usize) -> *mut u8 {
    runner::reserve(size)
}
#[no_mangle]
pub extern "C" fn start() -> usize {
    runner::start(application::rv_main(), cfg!(rustv_console))
}
#[no_mangle]
pub extern "C" fn step() -> usize {
    runner::step()
}
#[no_mangle]
pub extern "C" fn message() -> *const u8 {
    runner::message()
}
#[no_mangle]
pub extern "C" fn pixels() -> *const u8 {
    runner::pixels()
}
#[no_mangle]
pub extern "C" fn file_bytes() -> *const u8 {
    runner::file_bytes()
}
#[no_mangle]
pub extern "C" fn samples() -> *const f32 {
    runner::samples()
}
