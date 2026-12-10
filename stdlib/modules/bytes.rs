// SPDX-License-Identifier: GPL-3.0-only
use std::sync::Arc;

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
    u64::from(value[usize::try_from(index).expect("byte index exceeds platform size")])
}

pub async fn rv_starts_with(value: Arc<[u8]>, prefix: Arc<[u8]>) -> bool {
    value.starts_with(&prefix)
}

pub async fn rv_ends_with(value: Arc<[u8]>, suffix: Arc<[u8]>) -> bool {
    value.ends_with(&suffix)
}

pub async fn rv_contains_window(value: Arc<[u8]>, width: u64, needle: Arc<[u8]>) -> bool {
    assert!(width != 0, "window size must be non-zero");
    if width != needle.len() as u64 {
        return false;
    }
    value.windows(needle.len()).any(|window| window == &*needle)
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

fn subrange(data: Arc<[u8]>, start: u64, end: Option<u64>, inclusive: bool) -> Option<Arc<[u8]>> {
    let first = usize::try_from(start).ok()?;
    let last = match (end, inclusive) {
        (Some(index), true) => usize::try_from(index).ok()?.checked_add(1)?,
        (Some(index), false) => usize::try_from(index).ok()?,
        (None, false) => data.len(),
        (None, true) => return None,
    };
    if first == 0 && last == data.len() {
        return Some(data);
    }
    data.get(first..last).map(Arc::from)
}

pub async fn rv_get_range(
    data: Arc<[u8]>,
    start: u64,
    end: Option<u64>,
    inclusive: bool,
) -> Option<Arc<[u8]>> {
    subrange(data, start, end, inclusive)
}

pub async fn rv_index_range(
    data: Arc<[u8]>,
    start: u64,
    end: Option<u64>,
    inclusive: bool,
) -> Arc<[u8]> {
    subrange(data, start, end, inclusive).expect("byte range out of bounds")
}

/// One-based inclusive line range with the same LF/CRLF rules as BufRead::lines.
pub async fn rv_line_range(data: Arc<[u8]>, first: u64, last: u64) -> rustv_std::RvList<Arc<[u8]>> {
    let mut selected = Vec::new();
    if first > 0 && first <= last {
        for (i, raw) in data.split_inclusive(|b| *b == b'\n').enumerate() {
            let number = i as u64 + 1;
            if number > last { break; }
            if number >= first {
                let line = raw.strip_suffix(b"\n").map(|s| s.strip_suffix(b"\r").unwrap_or(s)).unwrap_or(raw);
                selected.push(Arc::from(line));
            }
        }
    }
    rustv_std::RvList::new(selected)
}

/// The first lines of a byte stream, preserving each original line terminator.
pub async fn rv_first_lines(data: Arc<[u8]>, count: u64) -> rustv_std::RvList<Arc<[u8]>> {
    let lines = data.split_inclusive(|byte| *byte == b'\n')
        .take(usize::try_from(count).unwrap_or(usize::MAX)).map(Arc::from).collect();
    rustv_std::RvList::new(lines)
}

/// Convert octets into a contiguous byte slice, rejecting out-of-range values.
pub async fn rv_from_octets(values: super::RvList<u64>) -> Option<Arc<[u8]>> {
    values.elements().map(|v| u8::try_from(v).ok())
        .collect::<Option<Vec<_>>>().map(Arc::from)
}

pub async fn rv_concat(a: Arc<[u8]>, b: Arc<[u8]>) -> Arc<[u8]> {
    [a.as_ref(), b.as_ref()].concat().into()
}
