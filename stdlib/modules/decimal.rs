// SPDX-License-Identifier: GPL-3.0-only
//! Decimal I/O shared by native and browser programs.
// Parse at the requested precision to avoid rounding through an f64.
pub async fn rv_parse_f32(value: String) -> Option<f32> {
    value.parse::<f32>().ok().filter(|n| n.is_finite())
}
pub async fn rv_parse_f64(value: String) -> Option<f64> {
    value.parse::<f64>().ok().filter(|n| n.is_finite())
}
pub async fn rv_decimal(value: f64) -> String {
    value.to_string()
}
pub async fn rv_fixed(value: f64, places: u64) -> Result<String, String> {
    if places > 20 {
        return Err("decimal precision exceeds 20".into());
    }
    if !value.is_finite() {
        return Err("expected a finite number".into());
    }
    Ok(format!("{:.*}", places as usize, value))
}

pub async fn rv_scientific(value: f64, places: u64) -> Result<String, String> {
    if places > 20 {
        return Err("scientific precision exceeds 20".into());
    }
    if !value.is_finite() {
        return Err("expected a finite number".into());
    }
    Ok(format!("{:.*e}", places as usize, value))
}
