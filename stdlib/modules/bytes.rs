// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::{RvByteIndex, RvSlice};
use std::sync::Arc;

#[path = "byte_runs.rs"]
mod runs;
pub use runs::{rv_ascii_runs, AsciiRun, AsciiRuns};

#[path = "byte_segments.rs"]
mod segments;
pub use segments::{
    rv_chunks, rv_chunks_exact, rv_first_lines, rv_iter_first_lines, rv_iter_line_range,
    rv_line_range, rv_windows, Chunks, Lines, Windows,
};

pub async fn rv_len(value: Arc<[u8]>) -> u64 {
    value.len() as u64
}

pub async fn rv_plain_utf8(value: Arc<[u8]>) -> bool {
    std::str::from_utf8(&value).is_ok() && !value.iter().any(|b| matches!(b, 0..=8 | 14..=31 | 127))
}

pub async fn rv_valid_utf8(value: Arc<[u8]>) -> bool {
    std::str::from_utf8(&value).is_ok()
}

pub async fn rv_get(value: Arc<[u8]>, index: u64) -> Option<u64> {
    value
        .get(usize::try_from(index).ok()?)
        .copied()
        .map(u64::from)
}

pub async fn rv_index(value: Arc<[u8]>, index: u64) -> u64 {
    value.element(index)
}

/// The index for each frequency is the unsigned value of the byte.
pub async fn rv_histogram(value: Arc<[u8]>) -> rustv_std::RvList<u64> {
    let mut counts = [0; 256];
    for &byte in value.iter() {
        counts[usize::from(byte)] += 1;
    }
    rustv_std::RvList::new(counts.into())
}

fn find_from(data: &[u8], start: u64, byte: u64, equal: bool) -> Option<u64> {
    let offset = usize::try_from(start).ok()?;
    let byte = u8::try_from(byte).ok()?;
    let position = data.get(offset..)?.iter().position(|&b| (b == byte) == equal)?;
    Some(start + position as u64)
}

pub async fn rv_find_byte(data: Arc<[u8]>, start: u64, byte: u64) -> Option<u64> {
    find_from(&data, start, byte, true)
}

pub async fn rv_find_not(data: Arc<[u8]>, start: u64, byte: u64) -> Option<u64> {
    find_from(&data, start, byte, false)
}

pub async fn rv_contains(value: Arc<[u8]>, byte: u64) -> bool {
    u8::try_from(byte).is_ok_and(|byte| value.contains(&byte))
}

pub async fn rv_starts_with(value: Arc<[u8]>, prefix: Arc<[u8]>) -> bool {
    value.starts_with(&prefix)
}

pub async fn rv_ends_with(value: Arc<[u8]>, suffix: Arc<[u8]>) -> bool {
    value.ends_with(&suffix)
}

pub async fn rv_find(value: Arc<[u8]>, needle: Arc<[u8]>) -> Option<u64> {
    memchr::memmem::find(&value, &needle).map(|i| i as u64)
}

pub async fn rv_rfind(value: Arc<[u8]>, needle: Arc<[u8]>) -> Option<u64> {
    memchr::memmem::rfind(&value, &needle).map(|i| i as u64)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitPair {
    pub p_first: Arc<[u8]>,
    pub p_second: Arc<[u8]>,
}

fn split_at(value: &[u8], index: usize, width: usize) -> SplitPair {
    SplitPair {
        p_first: value[..index].into(),
        p_second: value[index + width..].into(),
    }
}

pub async fn rv_split_once(value: Arc<[u8]>, separator: Arc<[u8]>) -> Option<SplitPair> {
    let index = memchr::memmem::find(&value, &separator)?;
    Some(split_at(&value, index, separator.len()))
}

pub async fn rv_rsplit_once(value: Arc<[u8]>, separator: Arc<[u8]>) -> Option<SplitPair> {
    let index = memchr::memmem::rfind(&value, &separator)?;
    Some(split_at(&value, index, separator.len()))
}

pub async fn rv_strip_prefix(value: Arc<[u8]>, prefix: Arc<[u8]>) -> Option<Arc<[u8]>> {
    if prefix.is_empty() {
        return Some(value);
    }
    value.strip_prefix(prefix.as_ref()).map(Arc::from)
}

pub async fn rv_strip_suffix(value: Arc<[u8]>, suffix: Arc<[u8]>) -> Option<Arc<[u8]>> {
    if suffix.is_empty() {
        return Some(value);
    }
    value.strip_suffix(suffix.as_ref()).map(Arc::from)
}

pub async fn rv_contains_window(value: Arc<[u8]>, width: u64, needle: Arc<[u8]>) -> bool {
    assert!(width != 0, "window size must be non-zero");
    if width != needle.len() as u64 {
        return false;
    }
    memchr::memmem::find(&value, &needle).is_some()
}

fn membership(set: &[u8]) -> [bool; 256] {
    let mut member = [false; 256];
    for &byte in set {
        member[usize::from(byte)] = true;
    }
    member
}

pub async fn rv_contains_any(value: Arc<[u8]>, set: Arc<[u8]>) -> bool {
    let member = membership(&set);
    value.iter().any(|&byte| member[usize::from(byte)])
}

pub async fn rv_all_in_set(value: Arc<[u8]>, set: Arc<[u8]>) -> bool {
    let member = membership(&set);
    value.iter().all(|&byte| member[usize::from(byte)])
}

pub async fn rv_option_in_set(value: Option<u64>, set: Arc<[u8]>) -> bool {
    value
        .and_then(|v| u8::try_from(v).ok())
        .is_some_and(|byte| set.contains(&byte))
}

pub async fn rv_get_range(
    data: Arc<[u8]>,
    start: u64,
    end: Option<u64>,
    inclusive: bool,
) -> Option<Arc<[u8]>> {
    data.get_range(start, end, inclusive)
}

pub async fn rv_index_range(
    data: Arc<[u8]>,
    start: u64,
    end: Option<u64>,
    inclusive: bool,
) -> Arc<[u8]> {
    data.slice(start, end, inclusive)
}

/// Convert octets into a contiguous byte slice, rejecting out-of-range values.
pub async fn rv_from_octets(values: super::RvList<u64>) -> Option<Arc<[u8]>> {
    values.elements().map(|v| u8::try_from(v).ok())
        .collect::<Option<Vec<_>>>().map(Arc::from)
}

pub async fn rv_concat(a: Arc<[u8]>, b: Arc<[u8]>) -> Arc<[u8]> {
    [a.as_ref(), b.as_ref()].concat().into()
}

pub async fn rv_utf8_lossy(value: Arc<[u8]>) -> String {
    String::from_utf8_lossy(&value).into_owned()
}

pub async fn rv_join(parts: super::RvList<Arc<[u8]>>, separator: Arc<[u8]>) -> Arc<[u8]> {
    let mut out = Vec::new();
    for (i, part) in parts.elements().enumerate() {
        if i != 0 {
            out.extend_from_slice(&separator);
        }
        out.extend_from_slice(&part);
    }
    out.into()
}
