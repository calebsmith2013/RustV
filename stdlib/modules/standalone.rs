// SPDX-License-Identifier: GPL-3.0-only
//! Native modules for programs that drive their own main and child tasks.
//! Keep this set in sync with the compiler's standalone import checks.
extern crate self as rustv_modules;
mod native_core {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/native_core.rs"));
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/shared_modules.rs"));

// Full file adapters also use private search and OS error helpers here.
#[allow(dead_code)]
pub mod bytes;
#[allow(dead_code)]
pub mod error;
pub mod iter;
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

// Tables accept byte-preserving CSV rows without exposing file streams.
#[allow(dead_code)]
#[path = "csv/csv_format.rs"]
mod csv_format;

// Internal helpers for RustV protocols and text. These modules expose
// more operations in the full SDK, including authenticated decryption.
#[allow(dead_code, unused_imports)]
#[path = "encoding_values.rs"]
mod encoding;
#[allow(dead_code, unused_imports)]
mod unicode {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unicode_host.rs"));
}
#[allow(dead_code, unused_imports)]
mod url;
