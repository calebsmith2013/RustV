// SPDX-License-Identifier: GPL-3.0-only
//! Dense real matrices and vector calculations implemented in RustV.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/matrix.rs"));
include!("matrix_types.rs");
