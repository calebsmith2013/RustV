// SPDX-License-Identifier: GPL-3.0-only
// Panic boundary for the scalar math module.

pub(crate) mod host {
    // Report the original floating-point bounds when a clamp range is invalid.
    pub(crate) async fn rv_invalid_bounds(lower: f64, upper: f64) -> f64 {
        panic!("invalid clamp bounds: {:?}..{:?}", lower, upper)
    }
}
