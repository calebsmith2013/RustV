// SPDX-License-Identifier: GPL-3.0-only
// Cargo discovers test targets before rustc sees the generated RustV sources.
// The portable SDK keeps those sources under a directory for each target.
include!(concat!(
    env!("RUSTV_CORE_DIR"),
    "/",
    env!("CARGO_PKG_NAME"),
    "_test_",
    env!("CARGO_CRATE_NAME"),
    ".rs"
));
