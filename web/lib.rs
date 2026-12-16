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
pub use serde;
rustv_value_types!(
    list #[derive(serde::Serialize, serde::Deserialize)],
    map #[derive(serde::Serialize)]
);
include!("../bootstrap/map_serde.rs");
include!("../bootstrap/collections.rs");
include!("../bootstrap/sets.rs");
include!("../bootstrap/maps.rs");
include!("../bootstrap/scalar.rs");
include!("../bootstrap/pure.rs");
include!("../bootstrap/slices.rs");
include!("../bootstrap/sorting.rs");
include!("../bootstrap/texture.rs");

#[path = "../stdlib/modules/algorithms.rs"]
pub mod algorithms;
#[path = "../stdlib/modules/binary.rs"]
pub mod binary;
#[path = "../stdlib/modules/bytes.rs"]
pub mod bytes;
#[path = "../stdlib/modules/csv_format.rs"]
mod csv_format;
#[path = "../stdlib/modules/csv_typed.rs"]
mod csv_typed;
pub mod csv {
    pub use super::csv_format::*;
    pub use super::csv_typed::*;
    #[allow(unused)]
    mod writer {
        use rustv_std::prelude::*;
        include!(concat!(env!("RUSTV_CORE_DIR"), "/csv.rs"));
    }
    pub use writer::rv_row;
}
#[path = "../stdlib/modules/encoding.rs"]
pub mod encoding;
#[path = "../stdlib/modules/collections.rs"]
pub mod collections;
#[path = "../stdlib/modules/color.rs"]
pub mod color;
#[path = "../stdlib/modules/pcm.rs"]
pub mod pcm;
#[path = "../stdlib/modules/resample.rs"]
pub mod resample;
#[path = "../stdlib/modules/geo.rs"]
pub mod geo;
#[path = "../stdlib/modules/ip.rs"]
pub mod url;
#[path = "../stdlib/modules/json.rs"]
pub mod json;
#[path = "../stdlib/modules/math.rs"]
pub mod math;
#[path = "../stdlib/modules/matrix.rs"]
pub mod matrix;
#[path = "../stdlib/modules/numeric.rs"]
pub mod numeric;
#[path = "../stdlib/modules/seeded.rs"]
pub mod random;
#[path = "../stdlib/modules/raster.rs"]
pub mod raster;
#[path = "../stdlib/modules/storage.rs"]
pub mod storage;
#[path = "../stdlib/modules/sdl.rs"]
pub mod sdl;
#[path = "../stdlib/modules/seq.rs"]
pub mod seq;
#[path = "../stdlib/modules/statistics.rs"]
pub mod stats;
#[path = "../stdlib/modules/error.rs"]
pub mod error;
#[path = "../stdlib/modules/option.rs"]
pub mod option;
#[path = "../stdlib/modules/result.rs"]
pub mod result;
#[path = "../stdlib/modules/text.rs"]
pub mod text;
#[path = "../stdlib/modules/unicode.rs"]
pub mod unicode;
#[path = "../stdlib/modules/tween.rs"]
pub mod tween;
#[path = "../stdlib/modules/editing.rs"]
pub mod editing;
#[path = "../stdlib/modules/graph.rs"]
pub mod graph;
#[path = "../stdlib/modules/ranges.rs"]
pub mod ranges;
#[path = "../stdlib/modules/grid.rs"]
pub mod grid;
#[path = "../stdlib/modules/history.rs"]
pub mod history;
#[path = "../stdlib/modules/iter.rs"]
pub mod iter;
#[path = "../stdlib/modules/music.rs"]
pub mod music;

#[allow(non_camel_case_types, non_snake_case, unused_parens, unused_braces)]
mod portable {
    use super::*;
    use crate as rustv_modules;
    include!(env!("RUSTV_WEB_CORE"));
}

#[path = "../native/lantern.rs"]
pub mod lantern;

pub async fn rv_args() -> RvList<PathBuf> {
    RvList::from_vec(lantern::web::arguments())
}

pub async fn rv_path(text: String) -> PathBuf {
    text.into()
}

pub async fn rv_path_text(path: PathBuf) -> Result<String, String> {
    path.into_os_string()
        .into_string()
        .map_err(|_| "expected a UTF-8 path".into())
}

pub async fn rv_write_bytes(path: String, data: Arc<[u8]>) {
    lantern::web::offer_file(path, data);
}

pub async fn rv_print(text: String) {
    lantern::web::write(&text, false, true);
}

pub async fn rv_stderr(text: String) {
    lantern::web::write(&text, true, true);
}

pub async fn rv_stdout_terminal() -> bool {
    false
}

/// The browser receives a finite input buffer with each invocation.
pub mod io {
    use super::lantern::web;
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
