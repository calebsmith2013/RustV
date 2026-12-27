// SPDX-License-Identifier: GPL-3.0-only
//! Compile the actual RustV front end and selected stateless SDK operations to
//! wasm32-unknown-unknown. Each execution uses a fresh instance with no imports.
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(dead_code, unexpected_cfgs)]

extern crate self as rustv_std;
use std::sync::Arc;

mod bridge;
#[path = "../build/visual/clips.rs"]
mod clips;
#[path = "../build/visual/light_pass.rs"]
mod light_pass;
mod frontend;
#[path = "../build/visual/polygons.rs"]
mod polygons;
#[path = "../stdlib/modules/random/seeded.rs"]
mod seeded;
use seeded as random;
#[path = "../stdlib/modules/url.rs"]
mod url;
#[path = "../stdlib/modules/regex/regex_text.rs"]
mod regex_text;
#[path = "../stdlib/modules/math_values.rs"]
mod math;
#[path = "../build/visual/replay_keys.rs"]
mod replay_keys;

pub mod prelude {
    pub use super::*;
    pub type TaskFuture<T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send>>;
}

// A browser program already runs on a dedicated, disposable Web Worker.
// These in-memory library calls require neither blocking I/O nor a scheduler.
pub async fn worker<T>(work: impl FnOnce() -> T) -> T {
    work()
}

include!("../bootstrap/value_types.rs");
include!("../bootstrap/collections.rs");
include!("../bootstrap/maps.rs");
include!("../bootstrap/sets.rs");
include!("../bootstrap/sorting.rs");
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

// The CLI help renderer measures display columns on both targets.
mod unicode {
    #[allow(unused, nonstandard_style)]
    #[forbid(unsafe_code)]
    pub(crate) mod shared {
        include!(concat!(env!("RUSTV_CORE_DIR"), "/unicode_text.rs"));
        pub(crate) use self::rustv::rustv_modules::text as text_values;
        pub(crate) use self::rustv::*;
    }

    pub async fn rv_width(value: String) -> u64 {
        shared::rv_width(value)
    }
}

#[path = "../stdlib/modules/cli.rs"]
mod cli;
#[allow(unused_imports)]
#[path = "../stdlib/modules/bytes.rs"]
mod byte_ops;
use byte_ops as bytes;

#[allow(unused_imports)]
#[path = "../stdlib/modules/encoding.rs"]
mod encoding;
#[path = "../stdlib/modules/hash/auth.rs"]
mod crypto;
#[forbid(unsafe_code)]
mod color {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/color_host.rs"));
}
#[allow(unused_imports)]
#[path = "../stdlib/modules/csv/csv_format.rs"]
mod csv_format;
#[path = "../stdlib/modules/docopt.rs"]
mod docopt;
#[path = "../stdlib/modules/stats.rs"]
mod stats;
#[path = "../stdlib/modules/storage.rs"]
mod storage;
#[allow(unused_imports)]
#[path = "../stdlib/modules/text_values.rs"]
mod text_ops;
use text_ops as text;
#[path = "../stdlib/modules/hash.rs"]
mod hash;
#[forbid(unsafe_code)]
mod qr {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/qr_host.rs"));
}
#[forbid(unsafe_code)]
mod raster {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/raster_host.rs"));
}
#[forbid(unsafe_code)]
mod sdl {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/sdl_host_adapter.rs"));
}
mod json_scan {
    include!("../stdlib/modules/json/json_source.rs");
    include!(concat!(env!("RUSTV_CORE_DIR"), "/playground_json.rs"));
}
#[path = "../stdlib/modules/json/json_model.rs"]
mod json;
#[path = "toml.rs"]
mod settings;
#[path = "../stdlib/modules/uuid.rs"]
mod identifiers;
