// SPDX-License-Identifier: GPL-3.0-only
//! Native modules for programs that drive their own main and child tasks.
//! Keep this set in sync with the compiler's standalone import checks.
extern crate self as rustv_modules;
use rustv_std::RvList;
mod native_core {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/native_core.rs"));
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/shared_modules.rs"));

// Full file adapters also use private search and OS error helpers here.
#[allow(dead_code)]
pub mod bytes;
#[forbid(unsafe_code)]
pub mod color {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/color_host.rs"));
}
#[allow(dead_code)]
pub mod error;
pub mod glob;
pub mod ids;
pub mod iter;
pub mod log;
#[path = "math_values.rs"]
pub mod math;
use rustv_temp::entropy;
#[path = "random/random_stream.rs"]
mod random_stream;
#[path = "random/seeded.rs"]
mod seeded;
pub mod random;
pub mod seq;
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod stats {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/stats_host.rs"));
}
const RECORD_SELECTION: Option<fn(&'static str)> = None;
include!("tasks.rs");
#[path = "text_values.rs"]
pub mod text;
pub mod terminal;
pub mod toml;
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod wav {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/wav_host.rs"));
}
pub mod time;
pub mod uuid;
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
pub mod xml {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/xml_host.rs"));
}

include!("files.rs");

#[forbid(unsafe_code)]
#[allow(non_upper_case_globals, non_snake_case, unused_parens)]
pub mod compression {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/compression_host.rs"));
}

#[forbid(unsafe_code)]
pub mod storage {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/storage_host.rs"));
}

// Use the direct record traits for typed I/O and compile the streaming
// codec from the same RustV source used by the full SDK.
#[allow(dead_code)]
mod zstandard {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/zstd.rs"));
}
#[forbid(unsafe_code)]
mod json_snapshot {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/json_snapshot_host.rs"));
}
#[path = "json/json_scan.rs"]
mod json_scan;
pub mod json;

// In commands, encoding remains internal. The hosted module also
// provides authenticated decryption and digest operations.
#[allow(dead_code, unused_imports)]
#[path = "encoding_values.rs"]
mod encoding;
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
