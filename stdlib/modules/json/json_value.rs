// SPDX-License-Identifier: GPL-3.0-only
#[allow(unused, nonstandard_style)]
mod values {
    use crate as rustv_modules;
    #[cfg(target_family = "wasm")]
    use crate::*;
    #[cfg(not(target_family = "wasm"))]
    use rustv_std::prelude::*;

    mod host {
        #[cfg(feature = "serde-records")]
        include!("record_values.rs");

        #[cfg(not(feature = "serde-records"))]
        pub(super) async fn rv_serialized<T: crate::json::record::Pack>(
            value: T,
        ) -> Result<super::rv__Record, String> {
            value.pack()
        }

        #[cfg(not(feature = "serde-records"))]
        pub(super) async fn rv_deserialized<T: crate::json::record::Unpack>(
            value: super::rv__Record,
        ) -> Result<T, String> {
            crate::json::rv_from_value(super::rv__dynamic_value(value, false).await).await
        }

        include!(concat!(env!("RUSTV_CORE_DIR"), "/record_nodes_host.rs"));

        pub(super) async fn rv_quoted_json(value: String) -> String {
            crate::json_scan::rustv::rv__json_string(value)
        }

        pub(super) async fn rv_number_text(bits: u64, single: bool) -> String {
            crate::json_scan::rustv::rv__number(bits, single)
        }
    }

    include!(concat!(env!("RUSTV_CORE_DIR"), "/json.rs"));
}

pub use values::{
    rv_encode_lines, rv_encode_pretty, rv_encode_record, rv_encode_record_pretty, rv_fixed,
    rv_number_between, rv_value,
};

include!("json_model.rs");
#[cfg(feature = "serde-records")]
include!("json_serde.rs");

// Synchronous decoder shared with the Parquet worker.
#[doc(hidden)]
pub fn parse_row(source: String) -> Result<Value, String> {
    model::rv__parse_row(source)
}
