// SPDX-License-Identifier: GPL-3.0-only
//! Supply the current RustV task identity to the RustV logger.
#![allow(unused_parens, unused_braces, non_snake_case)]
use rustv_std::prelude::*;

mod host {
    pub(super) async fn rv_task_id() -> Option<u64> {
        rustv_std::trace::task_id()
    }
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/log.rs"));
