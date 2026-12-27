// SPDX-License-Identifier: GPL-3.0-only
//! Bind screen size and scoped input. RustV selects streams and formats colors.

#[allow(unused, nonstandard_style)]
mod generated {
    use crate as rustv_modules;
    use rustv_std::prelude::*;

    mod host {
        pub(super) use crate::io::session::rv_interact;

        #[cfg(unix)]
        pub(super) async fn rv_dimensions(stream: u64) -> Option<(u64, u64)> {
            use crate::io::terminal::dimensions as read;
            use std::io;
            match stream {
                0 => read(io::stdin()),
                1 => read(io::stdout()),
                2 => read(io::stderr()),
                _ => None,
            }
        }

        #[cfg(windows)]
        pub(super) async fn rv_dimensions(stream: u64) -> Option<(u64, u64)> {
            use std::os::windows::io::AsRawHandle;
            // tests/programs/runtime/console_layout.c checks the Windows
            // layout. Only the four signed coordinates are interpreted.
            #[repr(C)]
            #[derive(Default)]
            struct ScreenInfo {
                buffer_and_cursor: [i16; 4],
                attributes: u16,
                window: [i16; 4],
                maximum: [i16; 2],
            }
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetConsoleScreenBufferInfo(handle: *mut std::ffi::c_void, info: *mut ScreenInfo) -> i32;
            }
            let handle = match stream {
                0 => std::io::stdin().as_raw_handle(),
                1 => std::io::stdout().as_raw_handle(),
                2 => std::io::stderr().as_raw_handle(),
                _ => return None,
            };
            let mut info = ScreenInfo::default();
            // SAFETY: the process owns the standard handle. The API borrows the
            // pointer only during the call, including for redirected handles.
            if unsafe { GetConsoleScreenBufferInfo(handle, &mut info) } == 0 {
                return None;
            }
            let [left, top, right, bottom] = info.window;
            crate::io::rv__console_window(left, top, right, bottom)
        }

        #[cfg(not(any(unix, windows)))]
        pub(super) async fn rv_dimensions(_: u64) -> Option<(u64, u64)> {
            None
        }
    }

    include!(concat!(env!("RUSTV_CORE_DIR"), "/terminal.rs"));
}

pub use generated::{
    rv_Colors as Colors, rv_Size as Size, rv_foreground, rv_reset_foreground, rv_rgb, rv_size,
    rv_stderr_colors, rv_stdout_colors, rv_with_screen,
};
