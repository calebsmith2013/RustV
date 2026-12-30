//! Literal decoding shared by the seed scanner and the RustV scanner.
use super::Result;

// The scanner consumed the opening quote. Return one escaped Rust string
// token, including the quotes. Equivalent spellings then compare equally in
// patterns and cannot introduce line breaks in the browser token stream.
#[cfg(not(rv_scanner))]
pub(super) fn quoted(chars: &mut impl Iterator<Item = char>) -> Result<String> {
    let mut value = String::new();
    loop {
        match chars.next() {
            Some('"') => return Ok(format!("{value:?}")),
            Some('\\') => value.push(escape(chars)?),
            None | Some('\n') => return Err("unterminated string".into()),
            Some(ch) => value.push(ch),
        }
    }
}

#[cfg(rv_scanner)]
pub(super) fn escape(chars: &mut impl Iterator<Item = char>) -> Result<char> {
    use super::scanner::{rv_escape_step, rv_Escape};
    let mut state = rv_Escape::v_Start;
    loop {
        let ch = chars.next().map_or(0x110000, u64::from);
        state = rv_escape_step(state, ch)?;
        if let rv_Escape::v_Value(code) = state {
            return char::from_u32(code as u32).ok_or_else(|| "invalid Unicode scalar value".into());
        }
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn escape(chars: &mut impl Iterator<Item = char>) -> Result<char> {
    Ok(match chars.next() {
        Some('n') => '\n',
        Some('r') => '\r',
        Some('t') => '\t',
        Some('0') => '\0',
        Some(ch @ ('"' | '\\' | '\'')) => ch,
        Some('x') => {
            let mut digit = || {
                chars
                    .next()
                    .and_then(|ch| ch.to_digit(16))
                    .ok_or("expected two hex digits after \\x")
            };
            let code = digit()? * 16 + digit()?;
            if code > 127 {
                return Err(
                    "\\x escapes are ASCII only. Use \\u{...} for text or hex\"...\" for bytes"
                        .into(),
                );
            }
            code as u8 as char
        }
        Some('u') => unicode_escape(chars)?,
        _ => return Err("invalid escape".into()),
    })
}

#[cfg(not(rv_scanner))]
fn unicode_escape(chars: &mut impl Iterator<Item = char>) -> Result<char> {
    if chars.next() != Some('{') {
        return Err("expected \\u{...} with a Unicode scalar value".into());
    }
    let mut code = 0;
    let mut digits = 0;
    let mut separator = false;
    for ch in chars {
        if ch == '}' && digits > 0 && !separator {
            return char::from_u32(code).ok_or_else(|| "invalid Unicode scalar value".into());
        }
        if ch == '_' && digits > 0 && !separator {
            separator = true;
        } else if let Some(digit) = ch.to_digit(16).filter(|_| digits < 6) {
            separator = false;
            digits += 1;
            code = code * 16 + digit;
        } else {
            return Err("expected one to six hex digits in \\u{...}".into());
        }
    }
    Err("unterminated Unicode escape".into())
}

#[cfg(rv_scanner)]
pub(super) fn is_float(token: &str) -> bool {
    super::scanner::rv_float_candidate(token.len() as u64, |i| {
        u64::from(token.as_bytes()[i as usize])
    })
}

// The e in a hex integer is a digit. Likewise, 0xff32 and 0xff64 are
// integers even though they end with what looks like a float suffix.
#[cfg(not(rv_scanner))]
pub(super) fn is_float(token: &str) -> bool {
    !token.starts_with("0x")
        && !token.starts_with("0b")
        && !token.starts_with("0o")
        && (token.contains(['.', 'e', 'E']) || token.ends_with("f32") || token.ends_with("f64"))
}

#[cfg(not(rv_scanner))]
pub(super) fn float_separators(token: &str) -> bool {
    !token.starts_with('_')
        && !token.ends_with('_')
        && token.as_bytes().windows(3).all(|w| {
            w[1] != b'_' || w[0].is_ascii_digit() && w[2].is_ascii_digit()
        })
}

// Keep integer magnitudes as written until the parser has seen their sign.
// Round decimal floats to their declared precision once, before either the
// native backend or the browser sees the value.
#[cfg(not(rv_scanner))]
pub(super) fn float(token: &str) -> Result<String> {
    if !float_separators(token) {
        return Err("invalid separator in floating-point literal".into());
    }
    let digits = token
        .strip_suffix("f32")
        .or_else(|| token.strip_suffix("f64"))
        .unwrap_or(token)
        .replace('_', "");
    if digits.ends_with(['e', 'E', '+', '-']) {
        return Err("missing exponent digits".into());
    }
    if token.ends_with("f64") {
        let value: f64 = digits
            .parse()
            .map_err(|_| "invalid floating-point literal")?;
        if !value.is_finite() {
            return Err("f64 exceeds native range".into());
        }
        Ok(format!("{value:?}f64"))
    } else {
        let value: f32 = digits
            .parse()
            .map_err(|_| "invalid floating-point literal")?;
        if !value.is_finite() {
            return Err("f32 exceeds native range".into());
        }
        Ok(format!("{value:?}f32"))
    }
}
