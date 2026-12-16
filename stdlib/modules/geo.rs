// SPDX-License-Identifier: GPL-3.0-only
//! The same geographic transforms are used by native and compiled web apps.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::{RvAdd, RvInteger, RvPropagate};
include!(concat!(env!("RUSTV_CORE_DIR"), "/geo.rs"));
include!("geo_types.rs");
