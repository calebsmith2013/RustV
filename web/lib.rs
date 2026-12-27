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

#[path = "../stdlib/modules/algorithms.rs"]
pub mod algorithms;
#[path = "../stdlib/modules/binary.rs"]
pub mod binary;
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
#[path = "../stdlib/modules/collections.rs"]
pub mod collections;
#[path = "../stdlib/modules/hash/auth.rs"]
pub mod crypto;
#[cfg(not(feature = "console-only"))]
#[path = "../stdlib/modules/color.rs"]
pub mod color;
#[path = "../stdlib/modules/pcm.rs"]
pub mod pcm;
#[path = "../stdlib/modules/resample.rs"]
pub mod resample;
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
#[path = "../stdlib/modules/matrix.rs"]
pub mod matrix;
#[path = "../stdlib/modules/fat.rs"]
pub mod fat;
#[path = "../stdlib/modules/atlas.rs"]
pub mod atlas;
#[path = "../stdlib/modules/vision.rs"]
pub mod vision;
#[path = "../stdlib/modules/strokes.rs"]
pub mod strokes;
#[path = "../stdlib/modules/plot.rs"]
pub mod plot;
#[path = "../stdlib/modules/dsp.rs"]
pub mod dsp;
#[path = "../stdlib/modules/tracing.rs"]
pub mod tracing;
#[path = "../stdlib/modules/transformer.rs"]
pub mod transformer;
#[path = "../stdlib/modules/http_stream.rs"]
pub mod http_stream;
#[path = "../stdlib/modules/tokenizer.rs"]
pub mod tokenizer;
#[path = "../stdlib/modules/packed.rs"]
pub mod packed;
#[path = "../stdlib/modules/sensors.rs"]
pub mod sensors;
#[path = "../stdlib/modules/datagrid.rs"]
pub mod datagrid;
#[path = "../stdlib/modules/sse.rs"]
pub mod sse;
#[path = "../stdlib/modules/multipart.rs"]
pub mod multipart;
#[path = "../stdlib/modules/physics.rs"]
pub mod physics;
#[path = "../stdlib/modules/safetensors.rs"]
pub mod safetensors;
#[path = "../stdlib/modules/autodiff.rs"]
pub mod autodiff;
#[path = "../stdlib/modules/initrd.rs"]
pub mod initrd;
#[path = "../stdlib/modules/disk.rs"]
pub mod disk;
#[path = "../stdlib/modules/buffer.rs"]
pub mod buffer;
#[path = "../stdlib/modules/elf.rs"]
pub mod elf;
#[path = "../stdlib/modules/pe.rs"]
pub mod pe;
#[path = "../stdlib/modules/uefi.rs"]
pub mod uefi;
#[path = "../stdlib/modules/arduino.rs"]
pub mod arduino;
#[path = "../stdlib/modules/firmware.rs"]
pub mod firmware;
#[path = "../stdlib/modules/source.rs"]
pub mod source;
#[path = "../stdlib/modules/modbus.rs"]
pub mod modbus;
#[path = "../stdlib/modules/mqtt.rs"]
pub mod mqtt;
#[path = "../stdlib/modules/wire.rs"]
pub mod wire;
#[path = "../stdlib/modules/devices.rs"]
pub mod devices;
#[path = "../stdlib/modules/html.rs"]
pub mod html;
#[path = "../stdlib/modules/webapp.rs"]
pub mod webapp;
#[path = "../stdlib/modules/ui.rs"]
pub mod ui;
#[path = "../stdlib/modules/layout.rs"]
pub mod layout;
#[path = "../stdlib/modules/forms.rs"]
pub mod forms;
#[path = "../stdlib/modules/navigation.rs"]
pub mod navigation;
#[path = "../stdlib/modules/neural.rs"]
pub mod neural;
#[path = "../stdlib/modules/tensor.rs"]
pub mod tensor;
#[path = "../stdlib/modules/numeric.rs"]
pub mod numeric;
#[path = "../stdlib/modules/hash.rs"]
pub mod hash;
#[path = "../stdlib/modules/random/seeded.rs"]
pub mod random;
#[cfg(not(feature = "console-only"))]
#[path = "../stdlib/modules/raster.rs"]
pub mod raster;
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
#[path = "../stdlib/modules/option.rs"]
pub mod option;
#[path = "../stdlib/modules/result.rs"]
pub mod result;
#[path = "../stdlib/modules/text_values.rs"]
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

#[cfg(not(feature = "console-only"))]
#[allow(non_camel_case_types, non_snake_case, unused_parens, unused_braces)]
mod portable {
    use super::*;
    use crate as rustv_modules;
    include!(env!("RUSTV_WEB_CORE"));
}

#[cfg(not(feature = "console-only"))]
#[path = "../native/lantern.rs"]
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
