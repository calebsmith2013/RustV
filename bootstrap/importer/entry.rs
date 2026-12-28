// SPDX-License-Identifier: GPL-3.0-only
// Cargo needs one static crate root before the native sources exist.
include!(concat!(env!("OUT_DIR"), "/main.rs"));
