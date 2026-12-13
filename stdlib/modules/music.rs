// SPDX-License-Identifier: GPL-3.0-only
//! Note names, chords and beat-based scores shared with Lantern.
#![allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
use crate as rustv_modules;
use rustv_std::prelude::*;
include!(concat!(env!("RUSTV_CORE_DIR"), "/music.rs"));
include!("music_types.rs");
