// SPDX-License-Identifier: GPL-3.0-only
//! Bind one screen size query. RustV selects the stream and formats colors.

#[allow(unused, nonstandard_style)]
mod generated {
    use crate as rustv_modules;
    use rustv_std::prelude::*;

    mod host {
        #[cfg(unix)]
        pub(super) async fn rv_dimensions(stream: u64) -> Option<(u64, u64)> {
            use rustix::termios::tcgetwinsize;
            use std::io::{self, IsTerminal};
            fn read(handle: impl std::os::fd::AsFd + IsTerminal) -> Option<(u64, u64)> {
                if !handle.is_terminal() {
                    return None;
                }
                let size = tcgetwinsize(handle).ok()?;
                Some((size.ws_col.into(), size.ws_row.into()))
            }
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
    rv_stderr_colors, rv_stdout_colors,
};
