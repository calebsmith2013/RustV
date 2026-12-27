// SPDX-License-Identifier: GPL-3.0-only
pub type Series = rv_Series;
pub type Summary = rv_Summary;

impl Default for Series {
    // Start an empty series using the shared RustV constructor.
    fn default() -> Self {
        rv_series()
    }
}

mod host {
    // Single-rounding primitive for the compensated mean.
    pub(super) fn rv_fused(x: f64, y: f64, z: f64) -> f64 {
        x.mul_add(y, z)
    }
}
