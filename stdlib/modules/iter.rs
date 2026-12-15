// SPDX-License-Identifier: GPL-3.0-only
//! Lazy iterators implemented in RustV.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/iter.rs"));
include!("iter_types.rs");
