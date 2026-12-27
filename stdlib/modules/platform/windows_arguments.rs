// SPDX-License-Identifier: GPL-3.0-only
//! Only the original command line can distinguish quoted wildcards.
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCommandLineW() -> *mut u16;
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/windows_arguments.rs"));

pub(super) fn read() -> Vec<PathBuf> {
    // SAFETY: Windows owns this NUL-terminated UTF-16 buffer for the
    // lifetime of the process. Copy it without modifying or freeing it.
    let units = unsafe {
        let line = GetCommandLineW();
        if line.is_null() {
            return std::env::args_os().map(PathBuf::from).collect();
        }
        let mut length = 0;
        while *line.add(length) != 0 {
            length += 1;
        }
        std::slice::from_raw_parts(line, length).to_vec()
    };
    rustv::rv_expand(
        rustv::RvList::from_vec(units),
        |arg| PathBuf::from(OsString::from_wide(arg.as_slice())),
        crate::glob::command_matches,
    )
    .into_vec()
}
