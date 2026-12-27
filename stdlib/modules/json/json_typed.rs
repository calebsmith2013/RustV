// SPDX-License-Identifier: GPL-3.0-only
// Included by json.rs in native and compiled WebAssembly runtimes.

#[cfg(not(feature = "serde-records"))]
use self::record::{source as typed, tree as typed_tree, Unpack as Decode};
#[cfg(feature = "serde-records")]
use serde::de::DeserializeOwned as Decode;

#[cfg(any(feature = "serde-records", feature = "full"))]
#[forbid(unsafe_code)]
mod pages {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/json_pages_host.rs"));
}
#[cfg(all(feature = "full", not(feature = "serde-records")))]
pub(crate) use record::read_pages;

#[cfg(feature = "serde-records")]
#[path = "json_input.rs"]
mod input;
#[cfg(all(feature = "full", feature = "serde-records"))]
pub(crate) use input::read_pages;

#[cfg(feature = "serde-records")]
fn typed<T: Decode>(value: &mut Option<T>, src: syntax::rv__Source, at: u64) -> syntax::rv__Read {
    let mut reader = input::Reader::new(src, at);
    match events::read(&mut reader) {
        Ok(item) => {
            *value = Some(item);
            syntax::rv__Read(reader.at, None, false, syntax::RvList::new(Vec::new()))
        }
        Err((cause, events)) => syntax::rv__Read(
            cause.at.unwrap_or(reader.at),
            Some(cause.detail),
            cause.located,
            syntax::RvList::new(events),
        ),
    }
}

// The RustV scanner and diagnostic paths are identical for every destination.
// Pass only the final write through a temporary callback, with no allocation.
type SourceSlot<'a> = &'a mut dyn FnMut(syntax::rv__Source, u64) -> syntax::rv__Read;
type ValueSlot<'a> = &'a mut dyn FnMut(Value) -> syntax::rv__Read;

fn bind_text(text: String, bind: SourceSlot<'_>) -> Result<(), String> {
    syntax::rv_decode(text, bind)
}

fn bind_bytes(bytes: std::sync::Arc<[u8]>, bind: SourceSlot<'_>) -> Result<(), String> {
    syntax::rv_decode_bytes(bytes, bind)
}

fn bind_range(
    bytes: std::sync::Arc<[u8]>,
    start: u64,
    end: u64,
    bind: SourceSlot<'_>,
) -> Result<(), String> {
    syntax::rv__typed_range(bytes, start, end, bind)
}

fn bind_value(value: Value, bind: ValueSlot<'_>) -> Result<(), String> {
    syntax::rv_from_value(value, bind)
}

fn bind_at(value: Value, pointer: String, bind: ValueSlot<'_>) -> Result<(), String> {
    syntax::rv_decode_at(value, pointer, bind)
}

pub async fn rv_decode<T: Decode>(text: String) -> Result<T, String> {
    let mut item = None;
    bind_text(text, &mut |src, at| typed(&mut item, src, at))?;
    Ok(item.expect("successful JSON read"))
}

pub async fn rv_decode_bytes<T: Decode>(bytes: std::sync::Arc<[u8]>) -> Result<T, String> {
    read_bytes(bytes)
}

fn read_bytes<T: Decode>(bytes: std::sync::Arc<[u8]>) -> Result<T, String> {
    let mut item = None;
    bind_bytes(bytes, &mut |src, at| typed(&mut item, src, at))?;
    Ok(item.expect("successful JSON read"))
}

// Synchronous entry points for native callers with Serde records.
#[cfg(feature = "serde-records")]
#[doc(hidden)]
pub fn read_message<T: Decode>(bytes: &[u8]) -> Result<T, String> {
    read_bytes(std::sync::Arc::from(bytes))
}

#[cfg(all(feature = "full", not(feature = "serde-records")))]
pub(crate) fn write_message<T: record::Pack>(
    target: &mut dyn std::io::Write,
    value: &T,
) -> Result<(), String> {
    value.write(target)
}

#[cfg(feature = "serde-records")]
#[path = "json_output.rs"]
mod output;

#[cfg(feature = "serde-records")]
#[doc(hidden)]
pub fn write_message<T: serde::Serialize>(
    target: &mut dyn std::io::Write,
    value: &T,
) -> Result<(), String> {
    output::write(target, value)
}

pub async fn rv_pointer_text(parts: super::RvList<String>) -> String {
    syntax::rv_pointer_text(syntax::RvList::from_shared(parts.into_shared()))
}

pub async fn rv_pointer_parts(pointer: String) -> Result<super::RvList<String>, String> {
    syntax::rv_pointer_parts(pointer).map(|parts| super::RvList::from_shared(parts.into_shared()))
}

#[cfg(feature = "serde-records")]
#[path = "json_tree.rs"]
mod tree;

#[cfg(feature = "serde-records")]
fn typed_tree<T: Decode>(target: &mut Option<T>, item: Value) -> syntax::rv__Read {
    match events::read(tree::Tree(&item)) {
        Ok(value) => {
            *target = Some(value);
            syntax::rv__Read(0, None, false, syntax::RvList::new(Vec::new()))
        }
        Err((cause, events)) => syntax::rv__Read(
            cause.at.unwrap_or(0),
            Some(cause.detail),
            false,
            syntax::RvList::new(events),
        ),
    }
}

pub async fn rv_from_value<T: Decode>(value: Value) -> Result<T, String> {
    let mut item = None;
    bind_value(value, &mut |selected| typed_tree(&mut item, selected))?;
    Ok(item.expect("successful JSON conversion"))
}

pub async fn rv_decode_at<T: Decode>(value: Value, pointer: String) -> Result<T, String> {
    let mut item = None;
    bind_at(value, pointer, &mut |selected| {
        typed_tree(&mut item, selected)
    })?;
    Ok(item.expect("successful JSON selection"))
}
