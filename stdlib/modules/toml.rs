// SPDX-License-Identifier: GPL-3.0-only

#[allow(unused, nonstandard_style)]
mod syntax {
    use crate as rustv_modules;
    #[cfg(target_family = "wasm")]
    use crate::*;
    #[cfg(not(target_family = "wasm"))]
    use rustv_std::prelude::*;

    mod host {
        #[cfg(feature = "serde-records")]
        include!(concat!(env!("RUSTV_CORE_DIR"), "/json_record_values.rs"));
        #[cfg(not(feature = "serde-records"))]
        include!("toml_binding.rs");
        include!(concat!(env!("RUSTV_CORE_DIR"), "/toml_values.rs"));
    }

    include!(concat!(env!("RUSTV_CORE_DIR"), "/toml.rs"));
}
pub type Query = syntax::rv_Query;
pub type Document = syntax::rv_Document;
#[cfg(not(target_family = "wasm"))]
pub use syntax::{rv_decode, rv_encode, rv_encode_pretty};
pub use syntax::{
    rv_document, rv_edit_table, rv_fragment, rv_get_json, rv_get_text, rv_index, rv_is_table_at,
    rv_key, rv_parse, rv_query, rv_remove, rv_render, rv_restore_entry, rv_set_json, rv_set_text,
};
