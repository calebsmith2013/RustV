// SPDX-License-Identifier: GPL-3.0-only
// Compile callbacks separately from the slice-only codec interface.
include!(concat!(env!("RUSTV_CORE_DIR"), "/block_io.rs"));

#[path = "../input_blocks.rs"]
mod input;
pub(super) use input::{drain_input, fill_input};

#[path = "../output_blocks.rs"]
mod output;
pub(super) use output::write_buffer;

pub(super) fn flush(out: &mut dyn std::io::Write) -> std::io::Result<()> {
    let mut cause = None;
    rustv::rv_flush(|step| {
        output::send_once(out, &[], step).map_err(|e| {
            cause = Some(e);
            String::new()
        })
    })
    .map_err(|message| cause.unwrap_or_else(|| std::io::Error::other(message)))
}
