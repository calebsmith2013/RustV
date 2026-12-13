//! Scalar numeric operations for algorithms using IEEE binary32 and binary64.
pub async fn rv_from_int(value: u64) -> f32 { value as f32 }
pub async fn rv_real(value: u64) -> f64 { value as f64 }
pub async fn rv_widen(value: f32) -> f64 { f64::from(value) }
pub async fn rv_narrow(value: f64) -> f32 { value as f32 }
pub async fn rv_bits(value: f32) -> u64 { u64::from(value.to_bits()) }
pub async fn rv_bits64(value: f64) -> u64 { value.to_bits() }
pub async fn rv_log2_64(value: f64) -> f64 { value.log2() }
pub async fn rv_ln64(value: f64) -> f64 { value.ln() }
pub async fn rv_sqrt64(value: f64) -> f64 { value.sqrt() }
pub async fn rv_round64(value: f64) -> f64 { value.round() }

/// Require an exact nonnegative integer. u64::MAX as f64 is 2^64.
pub async fn rv_integer(value: f64) -> Option<u64> {
    if (0.0..18_446_744_073_709_551_616.0).contains(&value) && value.fract() == 0.0 {
        Some(value as u64)
    } else {
        None
    }
}

/// Discard fractional units only after checking the original value.
pub async fn rv_truncate_u64(value: f64) -> Option<u64> {
    if (0.0..18_446_744_073_709_551_616.0).contains(&value) {
        Some(value as u64)
    } else {
        None
    }
}

/// Format a finite double with a bounded number of fractional digits.
pub async fn rv_fixed64(value: f64, places: u64) -> Option<String> {
    if !value.is_finite() || places > 18 {
        return None;
    }
    Some(format!("{value:.prec$}", prec = places as usize))
}
