// SPDX-License-Identifier: GPL-3.0-only
//! In-memory SDK for compiled RustV programs. No host imports, threads or
//! filesystem access are needed to process an update.
#![forbid(unsafe_code)]
#![allow(unexpected_cfgs)]
extern crate self as rustv_std;
use std::{future::Future, path::PathBuf, sync::Arc};

#[path = "../stdlib/callbacks.rs"]
mod callbacks;
pub use callbacks::{RvAction, RvDirect, RvFunction};

pub mod prelude {
    pub use super::*;
    pub type TaskFuture<T> = std::pin::Pin<Box<dyn Future<Output = T> + Send>>;
}

pub async fn worker<T>(work: impl FnOnce() -> T) -> T {
    work()
}

include!("../bootstrap/value_types.rs");
include!("../bootstrap/collections.rs");
include!("../bootstrap/sets.rs");
include!("../bootstrap/maps.rs");
include!("../bootstrap/scalar.rs");
include!("../bootstrap/pure.rs");
include!("../bootstrap/slices.rs");
include!("../bootstrap/sorting.rs");
include!("../bootstrap/texture.rs");

include!(concat!(env!("RUSTV_CORE_DIR"), "/shared_modules.rs"));
#[path = "../stdlib/modules/bytes.rs"]
pub mod bytes;
#[path = "../stdlib/modules/csv/csv_format.rs"]
mod csv_format;
#[path = "../stdlib/modules/csv/csv_typed.rs"]
mod csv_typed;
pub mod csv {
    pub use super::csv_format::*;
    pub use super::csv_typed::*;
}
#[path = "../stdlib/modules/encoding.rs"]
pub mod encoding;
#[path = "../stdlib/modules/hash/auth.rs"]
pub mod crypto;
#[cfg(not(feature = "console-only"))]
#[forbid(unsafe_code)]
pub mod color {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/color_host.rs"));
}
#[path = "../stdlib/modules/geo.rs"]
pub mod geo;
#[path = "../stdlib/modules/url.rs"]
pub mod url;
#[path = "../stdlib/modules/json.rs"]
pub mod json;
#[path = "../stdlib/modules/json/json_scan.rs"]
mod json_scan;
#[path = "../stdlib/modules/math_values.rs"]
pub mod math;
#[path = "../stdlib/modules/hash.rs"]
pub mod hash;
#[path = "../stdlib/modules/random/seeded.rs"]
pub mod random;
#[cfg(not(feature = "console-only"))]
#[forbid(unsafe_code)]
pub mod raster {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/raster_host.rs"));
}
#[path = "../stdlib/modules/storage.rs"]
pub mod storage;
#[cfg(not(feature = "console-only"))]
#[forbid(unsafe_code)]
pub mod sdl {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/sdl_host_adapter.rs"));
}
#[path = "../stdlib/modules/seq.rs"]
pub mod seq;
#[path = "../stdlib/modules/statistics.rs"]
pub mod stats;
#[path = "../stdlib/modules/error.rs"]
pub mod error;
#[path = "../stdlib/modules/text_values.rs"]
pub mod text;
#[path = "../stdlib/modules/unicode.rs"]
pub mod unicode;
#[path = "../stdlib/modules/iter.rs"]
pub mod iter;

#[cfg(not(feature = "console-only"))]
#[allow(non_camel_case_types, non_snake_case, unused_parens, unused_braces)]
mod portable {
    use super::*;
    use crate as rustv_modules;
    include!(env!("RUSTV_WEB_CORE"));
}

#[cfg(not(feature = "console-only"))]
#[path = "../build/visual/lantern.rs"]
pub mod lantern;

#[cfg(not(feature = "console-only"))]
pub use lantern::web as runner;
#[cfg(feature = "console-only")]
#[path = "game.rs"]
pub mod runner;

pub async fn rv_args() -> RvList<PathBuf> {
    RvList::from_vec(runner::arguments())
}

pub async fn rv_write_bytes(path: String, data: Arc<[u8]>) {
    runner::offer_file(path, data);
}

pub async fn rv_print(text: String) {
    runner::write(&text, false, true);
}

pub async fn rv_stderr(text: String) {
    runner::write(&text, true, true);
}

pub async fn rv_stdout_terminal() -> bool {
    false
}

/// The browser receives a finite input buffer with each invocation.
pub mod io {
    use super::runner as web;
    pub use super::rv_stdout_terminal;
    pub use super::rv_stdout_terminal as rv_stderr_terminal;
    pub use super::rv_stdout_terminal as rv_stdin_terminal;

    pub async fn rv_read_line() -> Result<Option<String>, String> {
        Ok(web::read_line())
    }

    pub async fn rv_write_text(text: String) -> Result<(), String> {
        web::write(&text, false, false);
        Ok(())
    }

    pub async fn rv_write_line(text: String) -> Result<(), String> {
        web::write(&text, false, true);
        Ok(())
    }
}
