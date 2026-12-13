// SPDX-License-Identifier: GPL-3.0-only
//! Expose the same RustV functions to the native SDK and compiled web games.
#![allow(unused_parens, unused_braces)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/tween.rs"));
