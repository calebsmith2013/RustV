// SPDX-License-Identifier: GPL-3.0-only
// Files, local streams and processes share both their handle types and
// their platform adapters in the full and standalone libraries.
#[path = "../output_file.rs"]
mod output_file;

#[path = "csv/csv_typed.rs"]
mod csv_typed;
pub mod io;
#[cfg(unix)]
#[path = "net/local_socket.rs"]
mod local_socket;
#[cfg(windows)]
#[path = "net/local_socket_windows.rs"]
mod local_socket_windows;
#[cfg(not(any(unix, windows)))]
#[path = "net/local_socket_unavailable.rs"]
mod local_socket_unavailable;
pub mod process;

#[path = "../tree_walk.rs"]
mod tree_walk;
#[path = "fs/fs_copy.rs"]
mod fs_copy;
#[path = "fs/fs_directory.rs"]
mod fs_directory;
#[path = "fs/fs_lexical.rs"]
mod fs_lexical;
#[path = "fs/fs_paths.rs"]
mod fs_paths;
#[path = "fs/fs_read.rs"]
mod fs_read;
#[path = "fs/fs_write.rs"]
mod fs_write;
#[path = "fs/scoped_fs.rs"]
mod scoped_fs;
#[path = "fs/file_stream.rs"]
mod file_stream;
#[path = "fs/watch.rs"]
mod watch;
#[path = "fs/file_stamp.rs"]
mod file_stamp;
#[path = "fs/stamped_read.rs"]
mod stamped_read;
#[path = "fs/staged_text.rs"]
mod staged_text;
#[cfg(all(test, any(unix, all(windows, not(rustv_command_sdk)))))]
#[path = "tests/unit/socket_ready.rs"]
mod socket_ready_tests;
#[cfg(unix)]
#[path = "platform/private_state.rs"]
mod private_state;
#[cfg(windows)]
#[path = "platform/private_state_windows.rs"]
mod private_state;

#[cfg(windows)]
mod windows_private {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/windows_private.rs"));
}
#[cfg(windows)]
#[path = "platform/windows_pipe.rs"]
mod windows_pipe;

// Command-line reporting, compressed archives and streaming replacements
// operate on the same I/O handles as the file modules above.
pub mod cli;
pub mod streams;
pub mod system;

#[cfg(feature = "full")]
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod archive {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/archive_host.rs"));
}

#[path = "regex/regex_text.rs"]
mod regex_text;
#[path = "regex/replace.rs"]
mod replace;
pub mod regex {
    pub use super::regex_text::rv_escape;
    pub use super::replace::*;
}
