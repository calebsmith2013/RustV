// SPDX-License-Identifier: GPL-3.0-only
//! Literal arrays for native libraries. Parse and check each element even
//! for emit-header, which does not invoke the Rust compiler.
use super::{integer_value, Parser, Result};

impl Parser {
    pub(super) fn native_table(&mut self, kind: &str) -> Result<String> {
        let bits = match kind {
            "u8" | "i8" => 8,
            "u16" | "i16" => 16,
            "u32" | "i32" | "f32" => 32,
            "u64" | "i64" | "f64" => 64,
            _ => return Err(format!("unknown native table type {kind}")),
        };
        self.expect("(")?;
        let mut values = Vec::new();
        while !self.at(")") {
            let negative = self.at("-");
            if negative {
                self.discard()?;
            }
            let token = self.take()?;
            if !token.starts_with(|c: char| c.is_ascii_digit()) {
                return Err(format!("native.table_{kind} expects numeric literals"));
            }
            let value = if kind.starts_with('f') {
                float(&token, negative, kind)?
            } else {
                integer(&token, negative, kind, bits)?
            };
            values.push(value);
            if !self.at(",") {
                break;
            }
            self.discard()?;
        }
        self.expect(")")?;
        if values.is_empty() {
            return Err(format!("native.table_{kind} needs at least one number"));
        }
        Ok(format!(
            "rustv_modules::native::numeric_table!({kind}; {})",
            values.join(",")
        ))
    }
}

fn integer(token: &str, negative: bool, kind: &str, bits: u32) -> Result<String> {
    let signed = kind.starts_with('i');
    let literal = super::super::integers::Integer::literal(token);
    if token.contains('.') || !signed && (negative || literal.signed)
        || literal.bits != 64 && literal.name != kind {
        return Err(format!("expected a {kind} integer literal"));
    }
    let suffix;
    let input = if signed && !literal.signed {
        suffix = format!("{token}i64");
        suffix.as_str()
    } else {
        token
    };
    let (value, _) = integer_value(input, negative)?;
    let bound = 1i128 << (bits - u32::from(signed));
    if value < -bound || value >= bound {
        return Err(format!("native.table_{kind} element out of range"));
    }
    Ok(format!("{value}{kind}"))
}

fn float(token: &str, negative: bool, kind: &str) -> Result<String> {
    let explicit = token.ends_with("f32") || token.ends_with("f64");
    if !token.contains('.') && !explicit || kind == "f32" && token.ends_with("f64") {
        return Err(format!("expected a {kind} decimal literal"));
    }
    let digits = token
        .strip_suffix("f32")
        .or_else(|| token.strip_suffix("f64"))
        .unwrap_or(token);
    if digits.contains("__")
        || digits.contains("_.")
        || digits.contains("._")
        || digits.ends_with('_')
    {
        return Err("invalid separator in floating-point literal".into());
    }
    let digits = digits.replace('_', "");
    let valid = if kind == "f32" {
        digits.parse::<f32>().is_ok_and(f32::is_finite)
    } else {
        digits.parse::<f64>().is_ok_and(f64::is_finite)
    };
    if !valid {
        return Err(format!("expected a finite {kind} literal"));
    }
    let sign = if negative { "-" } else { "" };
    Ok(format!("{sign}{digits}{kind}"))
}
