// SPDX-License-Identifier: GPL-3.0-only
//! RustV deques, priority queues and ordered maps shared with hosts and the playground.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/collections.rs"));
include!("collections_types.rs");
