// SPDX-License-Identifier: GPL-3.0-only
//! Shared UTF-8 ranges and copy-on-write output storage.
use rustv_std::RvList;
use std::convert::TryFrom as _;
use std::sync::Arc;

#[derive(Clone)]
pub struct View {
    backing: Arc<String>,
    start: usize,
    end: usize,
}

impl View {
    fn whole(backing: Arc<String>) -> Self {
        Self { start: 0, end: backing.len(), backing }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.backing[self.start..self.end]
    }

    // Internal callers have already checked both UTF-8 boundaries.
    pub(crate) fn part(&self, start: usize, end: usize) -> Self {
        debug_assert!(self.as_str().get(start..end).is_some());
        Self { backing: self.backing.clone(), start: self.start + start, end: self.start + end }
    }
}

impl PartialEq for View {
    fn eq(&self, other: &Self) -> bool { self.as_str() == other.as_str() }
}
impl Eq for View {}

pub async fn rv_view(value: String) -> View { View::whole(Arc::new(value)) }

pub async fn rv_view_text(value: View) -> String {
    if value.start == 0 && value.end == value.backing.len() {
        Arc::unwrap_or_clone(value.backing)
    } else {
        value.as_str().to_owned()
    }
}

pub async fn rv_subview(value: View, start: u64, end: u64) -> Option<View> {
    let start = usize::try_from(start).ok()?;
    let end = usize::try_from(end).ok()?;
    value.as_str().get(start..end)?;
    Some(value.part(start, end))
}

pub async fn rv_view_len(value: View) -> u64 { (value.end - value.start) as u64 }

pub async fn rv_view_byte(value: View, index: u64) -> Option<u8> {
    value.as_str().as_bytes().get(usize::try_from(index).ok()?).copied()
}

pub async fn rv_view_scalar(value: View, offset: u64) -> Option<u32> {
    value.as_str().get(usize::try_from(offset).ok()?..)?.chars().next().map(u32::from)
}

pub async fn rv_view_find(value: View, needle: String) -> Option<u64> {
    value.as_str().find(needle.as_str()).map(|i| i as u64)
}

pub async fn rv_view_trim(value: View) -> View {
    let data = value.as_str();
    let start = data.len() - data.trim_start().len();
    value.part(start, start + data[start..].trim_end().len())
}

pub async fn rv_view_split(value: View, separator: String) -> RvList<View> {
    let mut next = 0;
    let parts = value.as_str().split(separator.as_str()).map(|part| {
        let start = next;
        let end = start + part.len();
        next = end + separator.len();
        value.part(start, end)
    });
    RvList::from_vec(parts.collect())
}

pub async fn rv_view_join(parts: RvList<View>, separator: String) -> Result<String, String> {
    // Compute the exact byte length once and copy straight from the ranges.
    let parts = parts.as_slice();
    let too_large = || "joined views are too large".to_owned();
    let separators = parts.len().saturating_sub(1).checked_mul(separator.len()).ok_or_else(too_large)?;
    let bytes = parts.iter().try_fold(separators, |n, part| n.checked_add(part.as_str().len()))
        .ok_or_else(too_large)?;
    let mut result = String::new();
    result.try_reserve_exact(bytes).map_err(|_| too_large())?;
    for (i, item) in parts.iter().enumerate() {
        if i != 0 { result.push_str(&separator); }
        result.push_str(item.as_str());
    }
    Ok(result)
}

#[derive(Clone, PartialEq, Eq)]
pub struct Builder(Arc<String>);

pub async fn rv_builder() -> Builder { Builder(Arc::new(String::new())) }

pub async fn rv_builder_len(output: Builder) -> u64 { output.0.len() as u64 }

pub async fn rv_builder_reserve(mut output: Builder, additional: u64) -> Result<Builder, String> {
    let extra = usize::try_from(additional).map_err(|_| "text capacity too large".to_owned())?;
    if extra > output.0.capacity() - output.0.len() || (extra != 0 && Arc::strong_count(&output.0) > 1) {
        Arc::make_mut(&mut output.0).try_reserve(extra).map_err(|_| "text capacity too large".to_owned())?;
    }
    Ok(output)
}

pub async fn rv_builder_append(mut output: Builder, value: String) -> Builder {
    if !value.is_empty() {
        if output.0.is_empty() && output.0.capacity() < value.len() {
            output.0 = Arc::new(value);
        } else {
            Arc::make_mut(&mut output.0).push_str(&value);
        }
    }
    output
}

pub async fn rv_builder_append_view(mut output: Builder, value: View) -> Builder {
    let text = value.as_str();
    if !text.is_empty() { Arc::make_mut(&mut output.0).push_str(text); }
    output
}

pub async fn rv_builder_push(mut output: Builder, code: u64) -> Option<Builder> {
    let ch = char::from_u32(u32::try_from(code).ok()?)?;
    Arc::make_mut(&mut output.0).push(ch);
    Some(output)
}

pub async fn rv_builder_truncate(mut output: Builder, end: u64) -> Option<Builder> {
    let end = usize::try_from(end).ok()?;
    if !output.0.is_char_boundary(end) { return None; }
    if end != output.0.len() {
        if let Some(data) = Arc::get_mut(&mut output.0) {
            data.truncate(end);
        } else {
            output.0 = Arc::new(output.0[..end].to_owned());
        }
    }
    Some(output)
}

pub async fn rv_builder_clear(mut output: Builder) -> Builder {
    if let Some(text) = Arc::get_mut(&mut output.0) {
        text.clear();
    } else {
        output.0 = Arc::new(String::new());
    }
    output
}

pub async fn rv_builder_view(output: Builder) -> View { View::whole(output.0) }

pub async fn rv_builder_finish(output: Builder) -> String { Arc::unwrap_or_clone(output.0) }
