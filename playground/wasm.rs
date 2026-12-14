// SPDX-License-Identifier: GPL-3.0-only
//! Compile the actual RustV front end and selected stateless SDK operations to
//! wasm32-unknown-unknown. Each execution uses a fresh instance with no imports.
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(dead_code, unexpected_cfgs)]

extern crate self as rustv_std;
use std::sync::Arc;

mod bridge;
#[path = "../native/clips.rs"]
mod clips;
#[path = "../native/light_pass.rs"]
mod light_pass;
mod frontend;
#[path = "../native/polygons.rs"]
mod polygons;
#[path = "../stdlib/modules/seeded.rs"]
mod seeded;
use seeded as random;
#[path = "../stdlib/modules/ip.rs"]
mod ip;
#[path = "../stdlib/modules/math.rs"]
mod math;
#[path = "../native/replay_format.rs"]
mod replay_format;

pub mod prelude {
    pub type TaskFuture<T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send>>;
}

// A browser program already runs on a dedicated, disposable Web Worker.
// These in-memory library calls require neither blocking I/O nor a scheduler.
pub async fn worker<T>(work: impl FnOnce() -> T) -> T {
    work()
}

include!("../bootstrap/value_types.rs");
rustv_value_types!(list, map);
include!("../bootstrap/collections.rs");
include!("../bootstrap/maps.rs");
include!("../bootstrap/sets.rs");
include!("../bootstrap/scalar.rs");
include!("../bootstrap/pure.rs");
include!("../bootstrap/slices.rs");
include!("../bootstrap/texture.rs");

#[path = "../stdlib/modules/seq.rs"]
mod seq;
#[allow(non_camel_case_types, non_snake_case, unused_imports, unused_parens, unused_braces)]
mod grid {
    use super::*;
    use crate as rustv_modules;
    include!("../build/grid.rs");
}

#[allow(non_camel_case_types, non_snake_case, unused_imports, unused_parens, unused_braces)]
mod art {
    use super::*;
    use crate as rustv_modules;
    include!("../build/lantern_art.rs");
}

#[path = "../stdlib/modules/cli.rs"]
mod cli;
#[allow(unused_imports)]
#[path = "../stdlib/modules/bytes.rs"]
mod byte_ops;
#[path = "../stdlib/modules/color.rs"]
mod color;
#[path = "../stdlib/modules/csv_format.rs"]
mod csv_format;
#[path = "../stdlib/modules/docopt.rs"]
mod docopt;
#[path = "../stdlib/modules/stats.rs"]
mod stats;
#[path = "../stdlib/modules/storage.rs"]
mod storage;
#[allow(unused_imports)]
#[path = "../stdlib/modules/text.rs"]
mod text_ops;
#[path = "../stdlib/modules/hash.rs"]
mod hash;
#[path = "../stdlib/modules/qr.rs"]
mod qr;
#[path = "../stdlib/modules/raster.rs"]
mod raster;
#[path = "../stdlib/modules/sdl.rs"]
mod sdl;
#[path = "../stdlib/modules/toml.rs"]
mod settings;
#[path = "../stdlib/modules/uuid.rs"]
mod identifiers;
