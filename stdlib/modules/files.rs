// SPDX-License-Identifier: GPL-3.0-only
// Files, local streams and processes share both their handle types and
// their platform adapters in the full and standalone libraries.
#[path = "../output_file.rs"]
mod output_file;

#[forbid(unsafe_code)]
mod csv_format {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/csv_format_host.rs"));
}
#[forbid(unsafe_code)]
mod csv_stream {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/csv_stream_host.rs"));
}
#[path = "csv/csv_typed.rs"]
mod csv_typed;
pub mod csv {
    pub use super::csv_typed::*;
    pub use super::csv_format::*;
    pub use super::csv_stream::*;
}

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
pub mod fs {
    #[allow(unused, nonstandard_style)]
    pub(super) mod policy {
        use crate as rustv_modules;
        use rustv_std::prelude::*;
        include!(concat!(env!("RUSTV_CORE_DIR"), "/fs.rs"));

        mod host {
            pub(super) use crate::watch::rv_install;

            use std::path::PathBuf;
            pub(super) async fn rv_destination(path: PathBuf) -> Result<PathBuf, String> {
                rustv_std::worker(move || crate::fs_directory::destination(path))
                    .await
                    .map_err(|error| error.to_string())
            }
        }
    }
    pub use policy::rv_watch_paths;
    pub use super::fs_write::{
        rv_lock, rv_lock_dir, Lock,
        rv_create_text, rv_replace_text, rv_replace_text_exact, rv_replace_text_preserving_mode,
        rv_replace_text_with_mode,
    };
    pub use super::fs_read::{
        rv_digest, Digest,
        rv_read_bounded, rv_read_bounded_detailed, rv_read_regular_bounded, rv_read_text_bounded,
    };
    pub(super) use super::fs_read::{read_limited, read_limited_vec, regular_reader};
    pub use super::fs_copy::*;
    pub use super::fs_directory::*;
    pub use super::fs_lexical::*;
    pub use super::fs_paths::{
        rv_exists, rv_is_directory, rv_canonical, rv_remove_file, rv_create_dirs,
        rv_application_dir, rv_checked_join, rv_child_directories, rv_directory, rv_link_kind,
        rv_permissions, rv_sibling,
    };
    pub use super::file_stream::*;
    pub use super::stamped_read::{rv_find_stamped, rv_read_range_stamped, rv_read_stamped, rv_sha256_stamped};
    pub use super::staged_text::{StagedText, rv_stage_text, rv_publish_staged, rv_update_text};
    pub use super::file_stamp::{DirectoryEntry, FileStamp, rv_entries, rv_entry_exists, rv_file_stamp, rv_remove_stamped};
    pub use super::watch::*;
    pub use super::scoped_fs::*;
    use super::*;
    #[derive(Clone)]
    pub struct Directory {
        pub p_location: String,
        pub p_parent: String,
        pub p_children: RvList<String>,
    }
}

#[cfg(unix)]
#[path = "platform/unix_process.rs"]
mod unix_process;
#[cfg(unix)]
#[path = "platform/unix_poll.rs"]
mod unix_poll;
#[cfg(windows)]
#[path = "platform/windows_poll.rs"]
mod windows_poll;
#[cfg(any(unix, windows))]
mod socket_ready {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/socket_ready.rs"));
}
#[cfg(all(test, any(unix, windows)))]
#[path = "tests/unit/socket_ready.rs"]
mod socket_ready_tests;
#[cfg(unix)]
#[path = "platform/private_state.rs"]
mod private_state;
#[cfg(windows)]
#[path = "platform/private_state_windows.rs"]
mod private_state;

#[cfg(windows)]
#[path = "platform/windows_private.rs"]
mod windows_private;
#[cfg(windows)]
#[path = "platform/windows_pipe.rs"]
mod windows_pipe;
#[cfg(windows)]
mod pipe_jobs {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/pipe_jobs.rs"));
}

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
