// SPDX-License-Identifier: GPL-3.0-only
//! Constant-space population moments shared by native, web and synchronous code.
use rustv_std::RvList;

#[derive(Clone, Copy, Default)]
pub struct Series {
    count: u64,
    minimum: f64,
    maximum: f64,
    total: f64,
    correction: f64,
    variance: f64,
    scaled: bool,
}

#[derive(Clone, Copy)]
pub struct Summary {
    pub p_count: u64,
    pub p_minimum: f64,
    pub p_maximum: f64,
    pub p_mean: f64,
    pub p_variance: f64,
    pub p_stddev: f64,
}

impl Series {
    // Keep a second part of the mean. Rounding a large center before
    // subtracting it from a neighboring sample can erase half the spread.
    fn center(&self) -> (f64, f64) {
        if self.minimum == self.maximum {
            return (self.minimum, 0.0);
        }
        let n = self.count as f64;
        let high = self.total / n;
        let remainder = (-high).mul_add(n, self.total) + self.correction;
        (high, remainder / n)
    }

    fn include(&mut self, x: f64) {
        let next = self.total + x;
        if self.total.abs() >= x.abs() {
            self.correction += (self.total - next) + x;
        } else {
            self.correction += (x - next) + self.total;
        }
        self.total = next;
    }

    // A partial population's variance can exceed the final variance by
    // at most the total count. Reserve those 64 exponent bits only after
    // overflow, leaving small readings and unscaled windows untouched.
    const SCALE: f64 = (1u64 << 32) as f64;

    fn reduced(&self) -> f64 {
        if self.scaled {
            self.variance
        } else {
            self.variance / (Self::SCALE * Self::SCALE)
        }
    }

    fn checked(mut self) -> Result<Self, String> {
        if self.scaled {
            self.variance *= Self::SCALE * Self::SCALE;
            self.scaled = false;
            if !self.variance.is_finite() {
                return Err("statistical overflow".into());
            }
        }
        Ok(self)
    }

    fn merge(mut self, other: Self) -> Result<Self, String> {
        if self.count == 0 {
            return Ok(other);
        }
        if other.count == 0 {
            return Ok(self);
        }
        let n = self
            .count
            .checked_add(other.count)
            .ok_or("too many observations")?;
        let minimum = self.minimum.min(other.minimum);
        let maximum = self.maximum.max(other.maximum);
        if minimum == maximum && minimum.abs() >= f64::MAX / u64::MAX as f64 {
            // No distinct neighbor at this magnitude has a representable
            // variance with these readings. Keep the exact constant center
            // without accumulating an overflowing sum.
            self.count = n;
            return Ok(self);
        }
        let (a, a_low) = self.center();
        let (b, b_low) = other.center();
        let delta = (b - a) + (b_low - a_low);
        let left = self.count as f64 / n as f64;
        let right = other.count as f64 / n as f64;
        // Parallel population variance. Weight each factor before multiplying
        // so a representable variance need not have a representable sum of squares.
        let within = self.variance * left + other.variance * right;
        let mut variance = within + (delta * left) * (delta * right);
        let scaled = self.scaled || other.scaled || !variance.is_finite();
        if scaled {
            let d = delta / Self::SCALE;
            variance = self.reduced() * left + other.reduced() * right + (d * left) * (d * right);
            if !variance.is_finite() {
                return Err("statistical overflow".into());
            }
        }
        self.include(other.total);
        self.correction += other.correction;
        if !(self.total + self.correction).is_finite() {
            return Err("statistical overflow".into());
        }
        Ok(Self {
            count: n,
            minimum,
            maximum,
            variance,
            scaled,
            ..self
        })
    }

    fn add(&mut self, value: f64) -> Result<(), String> {
        if !value.is_finite() {
            return Err("expected a finite observation".into());
        }
        *self = self.merge(Self {
            count: 1,
            minimum: value,
            maximum: value,
            total: value,
            correction: 0.0,
            variance: 0.0,
            scaled: false,
        })?;
        Ok(())
    }

    fn summary(&self) -> Option<Summary> {
        if self.count == 0 {
            return None;
        }
        let (high, low) = self.center();
        Some(Summary {
            p_count: self.count,
            p_minimum: self.minimum,
            p_maximum: self.maximum,
            p_mean: high + low,
            p_variance: self.variance,
            p_stddev: self.variance.sqrt(),
        })
    }
}

pub async fn rv_series() -> Series {
    Series::default()
}

// Window partials are private. Every public result checks the completed variance.
pub(crate) async fn rv_add_partial(mut series: Series, value: f64) -> Result<Series, String> {
    series.add(value)?;
    Ok(series)
}

pub async fn rv_add(mut series: Series, value: f64) -> Result<Series, String> {
    series.add(value)?;
    series.checked()
}

pub async fn rv_combine(first: Series, second: Series) -> Result<Series, String> {
    first.merge(second)?.checked()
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
        .checked()?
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
pub(super) fn median(data: &mut [f64]) -> Option<f64> {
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
