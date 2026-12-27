// SPDX-License-Identifier: GPL-3.0-only
// Native storage for RustV views and builders. All offsets passed to
// this adapter have already been checked against a live UTF-8 string.
use super::{rv__Capacity, Builder, View};
use std::convert::TryFrom as _;
use std::sync::Arc;

// Wrap an owned string in a view spanning all of its UTF-8 bytes.
pub(super) fn rv_share_text(source: String) -> View {
    let end = source.len();
    View { backing: Arc::new(source), start: 0, end }
}

// Select validated absolute byte bounds while retaining the backing text.
pub(super) fn rv_region(mut value: View, first: u64, last: u64) -> View {
    debug_assert!(value.backing.get(first as usize..last as usize).is_some());
    value.start = first as usize;
    value.end = last as usize;
    value
}

// Return the view's start and end offsets and the full storage length.
pub(super) fn rv_offsets(value: View) -> (u64, u64, u64) {
    (value.start as u64, value.end as u64, value.backing.len() as u64)
}

// Read a byte at an absolute position previously checked by the caller.
pub(super) fn rv_load_byte(value: View, position: u64) -> u8 {
    value.backing.as_bytes()[position as usize]
}

// Take the entire backing string, cloning it if other views still refer to it.
pub(super) fn rv_take_text(value: View) -> String {
    Arc::unwrap_or_clone(value.backing)
}

// Copy only the selected region into an owned string.
pub(super) fn rv_copy_text(value: View) -> String {
    value.as_str().to_owned()
}

// Report the stored length, allocation and sharing state alongside the builder.
pub(super) fn rv_capacity(output: Builder) -> rv__Capacity {
    let storage = &output.p_value.backing;
    let used = storage.len() as u64;
    let allocated = storage.capacity() as u64;
    let shared = Arc::strong_count(storage) > 1;
    rv__Capacity { p_output: output, p_used: used, p_allocated: allocated, p_shared: shared }
}

// Apply an update to private storage and refresh the end of the builder view.
fn edit(mut output: Builder, update: impl FnOnce(&mut String)) -> Builder {
    let text = Arc::make_mut(&mut output.p_value.backing);
    update(text);
    output.p_value.end = text.len();
    output
}

// Try to reserve additional bytes, returning none on conversion or allocation failure.
pub(super) fn rv_reserve_text(mut output: Builder, additional: u64) -> Option<Builder> {
    let count = usize::try_from(additional).ok()?;
    Arc::make_mut(&mut output.p_value.backing).try_reserve(count).ok()?;
    Some(output)
}

// Append an owned string to the builder.
pub(super) fn rv_append_text(output: Builder, value: String) -> Builder {
    edit(output, |text| text.push_str(&value))
}

// Append the visible text of a view without copying its surrounding bytes.
pub(super) fn rv_append_view(output: Builder, value: View) -> Builder {
    edit(output, |text| text.push_str(value.as_str()))
}

// Append a previously validated Unicode scalar.
pub(super) fn rv_append_point(output: Builder, point: u32) -> Builder {
    edit(output, |text| text.push(char::from_u32(point).expect("validated scalar")))
}

// Truncate the builder at a checked UTF-8 byte boundary.
pub(super) fn rv_shorten(output: Builder, end: u64) -> Builder {
    edit(output, |text| text.truncate(end as usize))
}

// Perform the platform-sized allocation once before copying any text.
pub(super) fn rv_repeated_space(width: u64, count: u64) -> String {
    let size = width.checked_mul(count).and_then(|n| usize::try_from(n).ok());
    String::with_capacity(size.expect("repeat count exceeds platform size"))
}

// Check for a scalar represented by one character in debug escaping.
pub(super) fn rv_printable_scalar(point: u64) -> bool {
    char::from_u32(point as u32).is_some_and(|ch| ch.escape_debug().count() == 1)
}
