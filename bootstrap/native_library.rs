// SPDX-License-Identifier: GPL-3.0-only
// Cargo needs a crate root before the compiler can read its module tree.
// Resolve the native RustV entry point in the current SDK's build directory.
// Each crate keeps its own lint policy in its manifest.
include!(concat!(env!("RUSTV_CORE_DIR"), "/", env!("CARGO_PKG_NAME"), ".rs"));
