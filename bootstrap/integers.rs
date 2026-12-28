// SPDX-License-Identifier: GPL-3.0-only
//! Storage and limits of each language integer. Use i128 for an exact
//! common domain including the extra negative magnitude of signed types.
use super::Result;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Integer {
    pub name: &'static str,
    pub bits: u32,
    pub signed: bool,
}

impl Integer {
    pub const WORD: Self = Self {
        name: "int",
        bits: 64,
        signed: false,
    };

    pub fn named(name: &str) -> Option<Self> {
        let (name, bits, signed) = match name {
            "int" => return Some(Self::WORD),
            "i64" => ("i64", 64, true),
            "i32" => ("i32", 32, true),
            "u32" => ("u32", 32, false),
            "i16" => ("i16", 16, true),
            "u16" => ("u16", 16, false),
            "i8" => ("i8", 8, true),
            "u8" => ("u8", 8, false),
            _ => return None,
        };
        Some(Self { name, bits, signed })
    }

    #[cfg(rv_scanner)]
    pub fn literal(token: &str) -> Self {
        let suffix = super::scanner::rv_integer_suffix(token.into());
        Self::named(&suffix).unwrap_or(Self::WORD)
    }

    #[cfg(not(rv_scanner))]
    pub fn literal(token: &str) -> Self {
        let Some(at) = token.rfind(['i', 'u']) else {
            return Self::WORD;
        };
        Self::named(&token[at..])
            .filter(|t| *t != Self::WORD)
            .unwrap_or(Self::WORD)
    }

    pub fn host(self) -> &'static str {
        if self == Self::WORD {
            "u64"
        } else {
            self.name
        }
    }

    pub fn bounds(self) -> (i128, i128) {
        let magnitude = 1i128 << (self.bits - u32::from(self.signed));
        (if self.signed { -magnitude } else { 0 }, magnitude - 1)
    }

    #[cfg(not(rv_scanner))]
    pub fn wrap(self, n: i128) -> i128 {
        let (lo, _) = self.bounds();
        ((n - lo) & ((1i128 << self.bits) - 1)) + lo
    }

    #[cfg(rv_scanner)]
    pub fn read(token: &str, negative: bool) -> Result<(i128, Self)> {
        let (magnitude, name) = super::scanner::rv_read_integer(token.into(), negative)?;
        let kind = Self::named(&name).expect("integer type from the RustV scanner");
        let value = i128::from(magnitude);
        Ok((if negative { -value } else { value }, kind))
    }

    #[cfg(not(rv_scanner))]
    pub fn read(token: &str, negative: bool) -> Result<(i128, Self)> {
        let ty = Self::literal(token);
        if negative && !ty.signed {
            return Err(
                "negative integer patterns need an i64 suffix or a narrower signed suffix".into(),
            );
        }
        let digits = if ty == Self::WORD {
            token
        } else {
            &token[..token.len() - ty.name.len()]
        };
        let limit = ty.bounds().1 as u64 + u64::from(negative);
        let value = match parse(digits, limit) {
            Magnitude::v_Invalid => return Err("invalid digits in integer literal".into()),
            Magnitude::v_Overflow => return Err(format!("{} exceeds native range", ty.name)),
            Magnitude::v_Number(n) => i128::from(n),
        };
        Ok((if negative { -value } else { value }, ty))
    }
}

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
enum Magnitude {
    v_Number(u64),
    v_Invalid,
    v_Overflow,
}

#[cfg(not(rv_scanner))]
fn parse(token: &str, limit: u64) -> Magnitude {
    let (digits, base) = match token.get(..2) {
        Some("0b") => (&token[2..], 2),
        Some("0o") => (&token[2..], 8),
        Some("0x") => (&token[2..], 16),
        _ => (token, 10),
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
        || !digits.chars().all(|ch| ch == '_' || ch.is_digit(base))
    {
        return Magnitude::v_Invalid;
    }
    let normalized;
    let digits = if digits.contains('_') {
        normalized = digits.replace('_', "");
        &normalized
    } else {
        digits
    };
    match u64::from_str_radix(digits, base) {
        Ok(n) if n <= limit => Magnitude::v_Number(n),
        _ => Magnitude::v_Overflow,
    }
}

#[cfg(rv_scanner)]
pub(super) fn check_bit_cast(target: &str, source: &str) -> Result<()> {
    super::scanner::rv_check_bit_cast(target.into(), source.into())
}

#[cfg(not(rv_scanner))]
pub(super) fn check_bit_cast(target: &str, source: &str) -> Result<()> {
    let width = |name: &str| match name {
        "f32" => 32,
        "f64" => 64,
        _ => Integer::named(name).map_or(0, |v| v.bits),
    };
    if width(target) == 0 {
        return Err("bit_cast needs a concrete integer or float destination".into());
    }
    if width(source) == 0 {
        return Err("bit_cast needs an integer or float with a known width".into());
    }
    if width(target) != width(source) {
        return Err(format!("bit_cast needs equal widths, found {source} and {target}"));
    }
    Ok(())
}

#[cfg(rv_scanner)]
pub(super) fn bit_cast_expression(target: &str, value: String) -> Result<String> {
    super::scanner::rv_bit_cast_expression(target.into(), value)
}

#[cfg(not(rv_scanner))]
pub(super) fn bit_cast_expression(target: &str, value: String) -> Result<String> {
    let name = if target == "u64" { "int" } else { target };
    check_bit_cast(name, name)?;
    Ok(format!("{target}::from_ne_bytes(({value}).to_ne_bytes())"))
}
