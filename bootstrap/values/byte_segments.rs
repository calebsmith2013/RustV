// SPDX-License-Identifier: GPL-3.0-only
// A fresh iterator cursor for each traversal of a RustV byte sequence.
use super::search::rustv::{
    rv_Chunks, rv_Lines, rv_Windows, rv__next_chunk, rv__next_line, rv__next_window,
};
use rustv_std::RvSequence;
use std::sync::Arc;

pub type Chunks = rv_Chunks;
pub type Windows = rv_Windows;
pub type Lines = rv_Lines;

// Advance the byte offset and item count independently for each traversal.
fn segments(
    mut read: impl FnMut(u64, u64) -> Option<(Arc<[u8]>, u64)>,
) -> impl Iterator<Item = Arc<[u8]>> {
    let (mut pos, mut taken) = (0, 0);
    std::iter::from_fn(move || {
        let (data, next) = read(pos, taken)?;
        pos = next;
        taken += 1;
        Some(data)
    })
}

impl RvSequence for Chunks {
    type Item = Arc<[u8]>;

    // Start a fresh cursor over the non-overlapping chunks.
    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_ {
        segments(move |pos, _| rv__next_chunk(self.clone(), pos))
    }
}

impl RvSequence for Windows {
    type Item = Arc<[u8]>;

    // Start a fresh cursor over the overlapping windows.
    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_ {
        segments(move |pos, _| rv__next_window(self.clone(), pos))
    }
}

impl RvSequence for Lines {
    type Item = Arc<[u8]>;

    // Start a fresh cursor that counts lines and stops at the view limit.
    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_ {
        segments(move |pos, taken| rv__next_line(self.clone(), pos, taken))
    }
}
