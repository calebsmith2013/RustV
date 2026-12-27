// SPDX-License-Identifier: GPL-3.0-only
#[cfg(feature = "full")]
pub use super::json_snapshot::{rv_read_zstd, rv_store_zstd};
#[cfg(feature = "serde-records")]
#[path = "json/json_events.rs"]
mod events;
use crate::json_scan::rustv as syntax;

// Cargo chooses the record ABI when it builds this SDK. A user of a
// prebuilt library can compile the emitted code with plain rustc, with
// no feature flags to duplicate or infer from the target architecture.
#[cfg(feature = "serde-records")]
#[doc(hidden)]
#[macro_export]
macro_rules! __rustv_record {
    (direct $item:item) => {};
    (serde $item:item) => {
        $item
    };
}

#[cfg(not(feature = "serde-records"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __rustv_record {
    (direct $item:item) => {
        $item
    };
    (serde $item:item) => {};
}

// Generated RustV code asks the SDK for the two directions together.
// With host support an existing Serde type already satisfies the bound.
#[cfg(feature = "serde-records")]
#[doc(hidden)]
pub trait Record: serde::Serialize + serde::de::DeserializeOwned {}
#[cfg(feature = "serde-records")]
impl<T: serde::Serialize + serde::de::DeserializeOwned> Record for T {}

#[cfg(not(feature = "serde-records"))]
#[doc(hidden)]
pub trait Record: record::Pack + record::Unpack {}
#[cfg(not(feature = "serde-records"))]
impl<T: record::Pack + record::Unpack> Record for T {}

#[doc(hidden)]
#[cfg_attr(feature = "serde-records", path = "json/record_field.rs")]
#[cfg_attr(not(feature = "serde-records"), path = "json/record_binding.rs")]
pub mod record;

#[doc(hidden)]
#[path = "json/replay.rs"]
pub mod replay;

include!("json/json_value.rs");
include!("json/json_typed.rs");
include!(concat!(env!("RUSTV_CORE_DIR"), "/json_stream_host.rs"));

// Other typed formats use the same RustV field and index diagnostics.
// There is no JSON token position for an already parsed record.
#[cfg(feature = "serde-records")]
pub(crate) fn read_record<'de, T, D>(input: D) -> Result<T, String>
where
    T: serde::de::DeserializeOwned,
    D: serde::Deserializer<'de>,
{
    events::read(input).map_err(|(cause, events)| {
        syntax::rv__diagnostic(
            "$".to_owned(),
            syntax::RvList::new(events),
            cause.to_string(),
            0,
            0,
        )
    })
}
