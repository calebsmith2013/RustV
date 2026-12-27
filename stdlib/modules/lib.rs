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
pub mod crypto;
#[allow(unused, nonstandard_style)]
pub mod db {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/db.rs"));
    pub type Config = rv_Config;
    pub type Dialect = rv_Dialect;
    pub type Remote = rv_Remote;
    pub type Statement = rv_Statement;
    pub type Table = rv_Table;
}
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
pub mod docopt;
#[allow(unused, nonstandard_style)]
pub mod dotenv {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/dotenv.rs"));
}
pub mod geo;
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
#[path = "statistics.rs"]
pub mod stats;
pub mod storage;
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
pub mod parallel;
#[cfg(feature = "full")]
pub mod syntax;
#[path = "regex/regex_text.rs"]
mod regex_text;
#[path = "regex/replace.rs"]
mod replace;
pub mod regex {
    pub use super::regex_text::rv_escape;
    pub use super::replace::*;
}

#[cfg(feature = "full")]
#[path = "json/json_snapshot.rs"]
mod json_snapshot;
#[cfg(feature = "full")]
use rustv_zstd as zstandard;
pub mod json;
#[path = "json/json_scan.rs"]
mod json_scan;
pub mod url;
#[cfg(feature = "full")]
pub mod http;
#[path = "csv/csv_format.rs"]
mod csv_format;
#[path = "csv/csv_stream.rs"]
mod csv_stream;
#[path = "csv/csv_typed.rs"]
mod csv_typed;
pub mod csv {
    pub use super::csv_typed::*;
    pub use super::csv_format::*;
    pub use super::csv_stream::*;
}
pub mod xml;
pub mod wav;
pub mod encoding;
pub mod log;
use rustv_temp::entropy;
#[path = "random/random_stream.rs"]
mod random_stream;
#[path = "random/seeded.rs"]
mod seeded;
pub mod random;
pub mod time;
mod task_cache {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_cache.rs"));
    #[cfg(test)]
    mod tests {
        include!("tests/unit/task_cache.rs");
    }
}
#[doc(hidden)]
pub mod task_buffer {
    pub mod error {
        include!(concat!(env!("RUSTV_CORE_DIR"), "/task_error.rs"));
    }
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_buffer.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_buffer.rs"]
mod task_buffer_tests;
#[doc(hidden)]
pub mod task_gate {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_gate.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_gate.rs"]
mod task_gate_tests;
#[doc(hidden)]
pub mod task_worker {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_worker.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_worker.rs"]
mod task_worker_tests;
#[doc(hidden)]
pub mod task_clock {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_clock.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_clock.rs"]
mod task_clock_tests;
mod task_signal {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_signal.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_signal.rs"]
mod task_signal_tests;
mod task_channels {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_channels.rs"));
}
#[doc(hidden)]
pub mod task_set {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_set.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_set.rs"]
mod task_set_tests;
mod task_jobs {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_jobs.rs"));
    #[cfg(test)]
    mod tests {
        include!("tests/unit/task_jobs.rs");
    }
}
mod task_pool {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_pool.rs"));
    #[cfg(test)]
    mod tests {
        include!("tests/unit/task_queue.rs");
    }
}
pub mod task {
    pub use super::task_buffer::error;
    pub use super::task_cache::*;
    pub use super::task_channels::*;
    pub use super::task_jobs::*;
    pub use super::task_pool::*;

    mod host {
        pub(super) async fn rv_available_cpus() -> Option<u64> {
            std::thread::available_parallelism().ok().map(|count| count.get() as u64)
        }
    }
    pub(super) mod policy {
        #![allow(unused_braces, unused_parens, nonstandard_style)]
        use super::host;
        use rustv_std::prelude::*;
        include!(concat!(env!("RUSTV_CORE_DIR"), "/task.rs"));
    }
    pub use policy::rv_cpu_count;
    pub(crate) use policy::rv__worker_limit as worker_limit;

    // The inline retry macro is also expanded in client crates.
    #[doc(hidden)]
    pub use super::task_cache::state::{
        rv_retry as retry_plan, rv__Retry as RetryPlan, rv__RetryStep as RetryStep,
    };
    #[doc(hidden)]
    pub use super::task_cache::state::{rv__retry_next as retry_next, rv__retry_start as retry_start};
}

pub mod error;
#[path = "text_values.rs"]
pub mod text;
pub mod unicode;

#[cfg(feature = "full")]
pub mod archive;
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
pub mod env;

#[cfg(unix)]
#[path = "platform/unix_process.rs"]
mod unix_process;
#[cfg(all(unix, any(feature = "full", target_os = "linux", target_os = "android")))]
#[path = "platform/unix_poll.rs"]
mod unix_poll;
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
