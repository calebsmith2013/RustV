// SPDX-License-Identifier: GPL-3.0-only
//! Sample statistics and linear models beside the running population summaries.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
#[path = "stats.rs"]
mod host;
pub use host::*;
use crate as rustv_modules;
use rustv_std::prelude::*;

include!(concat!(env!("RUSTV_CORE_DIR"), "/stats.rs"));
pub type Line = rv_Line;
