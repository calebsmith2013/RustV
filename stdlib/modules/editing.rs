// SPDX-License-Identifier: GPL-3.0-only
//! Unicode line editing shared with RustV programs and browser exports.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/editing.rs"));
include!("editing_types.rs");
