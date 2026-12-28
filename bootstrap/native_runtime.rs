// SPDX-License-Identifier: GPL-3.0-only
// The bootstrap interpreter and the installed SDK use the same base runtime.
// Keep the crate-wide safety lint on the outer entry used by both SDK builds.
#![forbid(unsafe_code)]

include!("runtime.rs");
include!("system.rs");
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_texture_adapter.rs"));
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_png_adapter.rs"));
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_glb_adapter.rs"));
mod snapshot_file;

include!(concat!(env!("RUSTV_CORE_DIR"), "/rustv_std.rs"));
