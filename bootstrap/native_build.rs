// SPDX-License-Identifier: GPL-3.0-only
// Cargo loads build scripts from the source tree before invoking rustc.
// Run the adapter translated for this build on the build host.
#![forbid(unsafe_code)]
include!(concat!(env!("RUSTV_CORE_DIR"), "/", env!("CARGO_PKG_NAME"), "_build.rs"));
