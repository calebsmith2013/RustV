// SPDX-License-Identifier: GPL-3.0-only
//! Allocation-free resampling windows shared by image and tensor code.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/resample.rs"));
include!("resample_types.rs");
