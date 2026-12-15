// SPDX-License-Identifier: GPL-3.0-only
//! Half-open spans, interval operations and coverage indexing.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/ranges.rs"));
include!("ranges_types.rs");
