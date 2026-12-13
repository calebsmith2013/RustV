// SPDX-License-Identifier: GPL-3.0-only
//! Portable processing of interleaved floating point samples.
#![allow(unused_parens, unused_braces)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/pcm.rs"));
