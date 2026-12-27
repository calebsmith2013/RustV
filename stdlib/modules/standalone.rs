// SPDX-License-Identifier: GPL-3.0-only
//! Native modules for programs that drive their own main and child tasks.
//! Keep this set in sync with the compiler's standalone import checks.
extern crate self as rustv_modules;
use rustv_std::RvList;
mod native_core {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/native_core.rs"));
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/shared_modules.rs"));

#[forbid(unsafe_code)]
pub mod color {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/color_host.rs"));
}
#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub mod error {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_error.rs"));
}
pub mod glob {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_glob.rs"));
}
pub mod ids {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_ids.rs"));
}
#[allow(unused_parens, unused_braces, non_snake_case)]
pub mod log {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_log.rs"));
}
pub mod math {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_math_values.rs"));
}
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod stats {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/stats_host.rs"));
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/host_tasks.rs"));
pub mod terminal {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_terminal.rs"));
}
pub mod toml {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_toml.rs"));
}
pub mod time {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_time.rs"));
}
pub mod uuid {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_uuid.rs"));
}
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod xml {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/xml_host.rs"));
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/host_files.rs"));
#[cfg(unix)]
mod unix_process {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unix_process.rs"));
}
#[cfg(unix)]
mod unix_poll {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unix_poll.rs"));
}

// Use the direct record traits for typed I/O and compile the streaming
// codec from the same RustV source used by the full SDK.
#[allow(dead_code)]
#[forbid(unsafe_code)]
mod zstandard {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/zstd.rs"));
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/json_adapter.rs"));

// Parquet uses these byte and text conversions across library boundaries.
// The compiler still requires the full SDK for an application importing
// std encoding, which also exposes authenticated decryption.
#[doc(hidden)]
pub mod encoding {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_encoding_values.rs"));
}
#[allow(unused_imports)]
#[forbid(unsafe_code)]
pub mod unicode {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unicode_host.rs"));
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/command_modules.rs"));
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod syntax {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/syntax_host.rs"));
}
