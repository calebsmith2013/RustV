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
pub mod toml;
pub mod iter;
pub mod uuid;
#[path = "math_values.rs"]
pub mod math;
#[cfg(test)]
#[forbid(unsafe_code)]
mod socket_pair {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/socket_pair_tests.rs"));
}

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
include!("files.rs");
pub mod bytes;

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
