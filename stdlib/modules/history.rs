// SPDX-License-Identifier: GPL-3.0-only
//! Bounded value history shared with synchronous hosts and the playground.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/history.rs"));
include!("history_types.rs");
