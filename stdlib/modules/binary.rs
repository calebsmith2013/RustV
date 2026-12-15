// SPDX-License-Identifier: GPL-3.0-only
//! Bounded readers and binary encoders implemented in RustV.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/binary.rs"));
include!("binary_types.rs");
