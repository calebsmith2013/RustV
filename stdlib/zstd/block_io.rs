// SPDX-License-Identifier: GPL-3.0-only
// Compile callbacks separately from the slice-only codec interface.
include!(concat!(env!("RUSTV_CORE_DIR"), "/block_io.rs"));

#[path = "../input_blocks.rs"]
mod input;
pub(super) use input::{drain_input, fill_input};
