// SPDX-License-Identifier: GPL-3.0-only
//! Population statistics for finite measurements. Series have value semantics.
use ::stats::{Commute, MinMax, OnlineStats};
use rustv_std::RvList;

#[cfg(not(target_arch = "wasm32"))]
#[path = "stats_table.rs"]
mod table;
#[cfg(not(target_arch = "wasm32"))]
pub use table::*;

#[derive(Clone, Default)]
pub struct Series {
    samples: OnlineStats,
    range: MinMax<f64>,
}

#[derive(Clone)]
pub struct Summary {
    pub p_count: u64,
    pub p_minimum: f64,
    pub p_maximum: f64,
    pub p_mean: f64,
    pub p_variance: f64,
    pub p_stddev: f64,
}

impl Series {
    fn add(&mut self, value: f64) -> Result<(), String> {
        if !value.is_finite() {
            return Err("expected a finite observation".into());
        }
        if self.samples.len() == usize::MAX {
            return Err("too many observations".into());
        }
        self.samples.add(value);
        if !self.samples.mean().is_finite() || !self.samples.variance().is_finite() {
            return Err("statistical overflow".into());
        }
        self.range.add(value);
        Ok(())
    }

    fn summary(&self) -> Option<Summary> {
        Some(Summary {
            p_count: self.samples.len() as u64,
            p_minimum: *self.range.min()?,
            p_maximum: *self.range.max()?,
            p_mean: self.samples.mean(),
            p_variance: self.samples.variance(),
            p_stddev: self.samples.stddev(),
        })
    }
}

pub async fn rv_series() -> Series {
    Series::default()
}

pub async fn rv_add(mut series: Series, value: f64) -> Result<Series, String> {
    series.add(value)?;
    Ok(series)
}

pub async fn rv_combine(mut first: Series, second: Series) -> Result<Series, String> {
    if first.samples.len() == 0 {
        return Ok(second);
    }
    if second.samples.len() == 0 {
        return Ok(first);
    }
    first
        .samples
        .len()
        .checked_add(second.samples.len())
        .ok_or("too many observations")?;
    first.samples.merge(second.samples);
    first.range.merge(second.range);
    if !first.samples.mean().is_finite() || !first.samples.variance().is_finite() {
        return Err("statistical overflow".into());
    }
    Ok(first)
}

pub async fn rv_summary(series: Series) -> Option<Summary> {
    series.summary()
}

pub async fn rv_summarize(values: RvList<f64>) -> Result<Summary, String> {
    let mut series = Series::default();
    for x in values.elements() {
        series.add(x)?;
    }
    series
        .summary()
        .ok_or_else(|| "expected at least one observation".into())
}

pub async fn rv_median(values: RvList<f64>) -> Result<f64, String> {
    if values.elements().any(|x| !x.is_finite()) {
        return Err("expected finite observations".into());
    }
    let mut data = values.elements().collect::<Vec<_>>();
    median(&mut data).ok_or_else(|| "expected at least one observation".into())
}

// Average the two middle values without overflowing on equal large values.
fn median(data: &mut [f64]) -> Option<f64> {
    if data.is_empty() {
        return None;
    }
    let n = data.len();
    let (lower, right, _) = data.select_nth_unstable_by(n / 2, f64::total_cmp);
    if n % 2 == 1 {
        return Some(*right);
    }
    let left = *lower.iter().max_by(|a, b| a.total_cmp(b))?;
    let sum = left + *right;
    Some(if sum.is_finite() {
        sum / 2.0
    } else {
        left / 2.0 + *right / 2.0
    })
}
