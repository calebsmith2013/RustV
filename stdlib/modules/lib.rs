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
include!(concat!(env!("RUSTV_CORE_DIR"), "/shared_modules.rs"));
#[forbid(unsafe_code)]
pub mod color {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/color_host.rs"));
}
pub mod crypto {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_crypto.rs"));
}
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
pub mod glob {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_glob.rs"));
}
pub mod hash {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_hash.rs"));
}
pub mod ids {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_ids.rs"));
}
pub mod net;
mod tls_client {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/tls_client.rs"));
}
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod stats {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/stats_host.rs"));
}
pub mod terminal {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_terminal.rs"));
}
pub mod toml {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_toml.rs"));
}
pub mod uuid {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_uuid.rs"));
}
pub mod math {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_math_values.rs"));
}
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
#[cfg(feature = "full")]
use rustv_zstd as zstandard;
include!(concat!(env!("RUSTV_CORE_DIR"), "/json_adapter.rs"));
#[cfg(feature = "full")]
pub mod http;
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod xml {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/xml_host.rs"));
}
pub mod encoding {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_encoding.rs"));
}
#[allow(unused_parens, unused_braces, non_snake_case)]
pub mod log {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_log.rs"));
}
pub mod time {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_time.rs"));
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/host_tasks.rs"));

#[allow(non_camel_case_types)]
pub mod error {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_error.rs"));
}
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod unicode {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unicode_host.rs"));
}

#[cfg(feature = "full")]
pub mod document;
#[cfg(feature = "full")]
pub mod git;
#[cfg(feature = "full")]
pub mod lfs;
include!(concat!(env!("RUSTV_CORE_DIR"), "/host_files.rs"));
#[cfg(unix)]
include!(concat!(env!("RUSTV_CORE_DIR"), "/unix_host.rs"));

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
