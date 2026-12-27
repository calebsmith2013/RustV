//! RustV standard module implementations. The compiler imports only requested namespaces.
// Nested record expansions also run under rustdoc, which supplies an
// external crate of this name. Resolve SDK-internal imports to this crate.
extern crate self as rustv_modules;

use rustv_std::RvList;

// Synchronous RustV modules share one runtime inside the native SDK.
mod native_core {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/native_core.rs"));
}

#[cfg(feature = "serde-records")]
pub use serde;
pub mod cli;
include!(concat!(env!("RUSTV_CORE_DIR"), "/shared_modules.rs"));
#[forbid(unsafe_code)]
pub mod color {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/color_host.rs"));
}
#[forbid(unsafe_code)]
#[allow(non_upper_case_globals, non_snake_case, unused_parens)]
pub mod compression {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/compression_host.rs"));
}
pub mod crypto;
include!(concat!(env!("RUSTV_CORE_DIR"), "/command_modules.rs"));
#[cfg(feature = "full")]
#[allow(unused, nonstandard_style)]
pub mod mssql {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/mssql.rs"));
    pub type Client = rv_Client;
    pub type Page = rv_Page;
}
#[allow(unused, nonstandard_style)]
pub mod mysql {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/mysql.rs"));
    pub type Column = rv_Column;
}
#[allow(unused, nonstandard_style)]
pub mod postgres {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/postgres.rs"));
}
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod docopt {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/docopt_host.rs"));
}
#[allow(unused, nonstandard_style)]
pub mod dotenv {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/dotenv.rs"));
}
pub mod glob;
pub mod hash;
pub mod ids;
pub mod net;
mod tls_client {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/tls_client.rs"));
}
#[cfg(feature = "graphics")]
#[forbid(unsafe_code)]
pub mod qr {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/qr_host.rs"));
}
#[cfg(feature = "graphics")]
#[forbid(unsafe_code)]
pub mod raster {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/raster_host.rs"));
}
#[cfg(feature = "graphics")]
#[forbid(unsafe_code)]
pub mod sdl {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/sdl_host_adapter.rs"));
}
pub mod seq;
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod stats {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/stats_host.rs"));
}
#[forbid(unsafe_code)]
pub mod storage {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/storage_host.rs"));
}
pub mod streams;
pub mod system;
pub mod terminal;
pub mod test;
#[path = "../output_file.rs"]
mod output_file;
pub mod toml;
pub mod iter;
pub mod uuid;
#[path = "math_values.rs"]
pub mod math;
// Native loopback servers share the transport. The WebAssembly SDK
// imports the HTTP codec directly and has no socket runtime.
#[doc(hidden)]
pub mod http_listener {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/http_listener.rs"));
}
#[cfg(feature = "full")]
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod syntax {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/syntax_host.rs"));
}
#[path = "regex/regex_text.rs"]
mod regex_text;
#[path = "regex/replace.rs"]
mod replace;
pub mod regex {
    pub use super::regex_text::rv_escape;
    pub use super::replace::*;
}

#[cfg(feature = "full")]
#[forbid(unsafe_code)]
mod json_snapshot {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/json_snapshot_host.rs"));
}
#[cfg(feature = "full")]
use rustv_zstd as zstandard;
pub mod json;
#[path = "json/json_scan.rs"]
mod json_scan;
#[cfg(feature = "full")]
pub mod http;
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
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod xml {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/xml_host.rs"));
}
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod wav {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/wav_host.rs"));
}
pub mod encoding;
pub mod log;
use rustv_temp::entropy;
#[path = "random/random_stream.rs"]
mod random_stream;
#[path = "random/seeded.rs"]
mod seeded;
pub mod random;
pub mod time;
const RECORD_SELECTION: Option<fn(&'static str)> = Some(test::selected);
include!("tasks.rs");

pub mod error;
#[path = "text_values.rs"]
pub mod text;
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod unicode {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unicode_host.rs"));
}

#[cfg(feature = "full")]
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod archive {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/archive_host.rs"));
}
#[cfg(feature = "full")]
pub mod document;
#[cfg(feature = "full")]
pub mod git;
#[cfg(feature = "full")]
pub mod lfs;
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

pub mod bytes;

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
#[cfg(unix)]
mod unix_ready {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unix_ready.rs"));
}
#[cfg(all(test, unix))]
#[path = "tests/unit/unix_ready.rs"]
mod unix_ready_tests;
#[cfg(unix)]
#[path = "platform/private_state.rs"]
mod private_state;
#[cfg(windows)]
#[path = "platform/private_state_windows.rs"]
mod private_state;
#[cfg(all(feature = "full", any(unix, windows)))]
pub mod service;
#[cfg(all(feature = "full", any(unix, windows)))]
pub mod vault;

#[cfg(feature = "full")]
pub mod desktop;

#[cfg(all(feature = "full", not(any(unix, windows))))]
#[path = "platform/admin_unavailable.rs"]
mod admin_unavailable;
#[cfg(all(feature = "full", not(any(unix, windows))))]
pub use admin_unavailable::{service,vault};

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
