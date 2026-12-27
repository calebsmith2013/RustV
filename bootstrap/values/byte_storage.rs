// SPDX-License-Identifier: GPL-3.0-only
// Contiguous storage and panic boundaries for RustV byte operations.
use std::convert::TryFrom as _;
use std::sync::Arc;

// Read the size of a shared byte allocation in octets.
pub(super) fn rv_length(data: Arc<[u8]>) -> u64 {
    data.len() as u64
}

// Create a zeroed buffer after checking that the length fits the host.
pub(super) fn rv_allocate(size: u64) -> Arc<[u8]> {
    vec![0; usize::try_from(size).expect("byte buffer too large")].into()
}

// Copy a span at the requested offset, cloning shared target storage on write.
pub(super) fn rv_copy_bytes(mut target: Arc<[u8]>, at: u64, data: Arc<[u8]>) -> Arc<[u8]> {
    let offset = usize::try_from(at).expect("byte index exceeds platform size");
    Arc::make_mut(&mut target)[offset..][..data.len()].copy_from_slice(&data);
    target
}

// Require a valid slice at the language's indexing boundary.
pub(super) fn rv_checked_range(range: Option<Arc<[u8]>>) -> Arc<[u8]> {
    range.expect("byte range out of bounds")
}

// Reject a window size of zero before searching.
pub(super) fn rv_check_width(width: u64) {
    assert!(width != 0, "window size must be non-zero");
}

// Return the nonzero step used by byte iterators.
pub(super) fn rv_segment_width(width: u64) -> u64 {
    assert!(width != 0, "byte segment width must be non-zero");
    width
}

// Construct a buffer from indexed reads, checking each byte conversion.
pub(super) fn rv_fill_bytes(size: u64, read: impl Fn(u64) -> u64) -> Arc<[u8]> {
    let count = usize::try_from(size).expect("byte buffer too large");
    (0..count).map(|i| u8::try_from(read(i as u64)).expect("invalid byte")).collect()
}

// Decode UTF-8 or report the length of the valid prefix in bytes.
pub(super) fn rv_store_text(source: Arc<[u8]>) -> Result<String, u64> {
    std::str::from_utf8(&source)
        .map(str::to_owned)
        .map_err(|error| error.valid_up_to() as u64)
}
