// SPDX-License-Identifier: GPL-3.0-only
//! Shared value operations and checked RustV callbacks.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use rustv_std::prelude::*;

#[path = "result_values.rs"]
mod values;
pub use values::*;

include!(concat!(env!("RUSTV_CORE_DIR"), "/result.rs"));
