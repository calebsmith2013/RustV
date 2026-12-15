// SPDX-License-Identifier: GPL-3.0-only
//! Population statistics for finite measurements. Series have value semantics.
#[path = "stats_series.rs"]
mod series;
pub use series::*;

#[cfg(not(target_arch = "wasm32"))]
#[path = "stats_table.rs"]
mod table;
#[cfg(not(target_arch = "wasm32"))]
pub use table::*;
