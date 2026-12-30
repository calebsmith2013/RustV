// SPDX-License-Identifier: GPL-3.0-only
//! Both scanners supply the same literal tokens. Expand an adjacent f"..."
//! into literal pieces and *ordinary expression tokens* here, so the browser,
//! seed and self-hosted components share escaping and source locations.
use super::{lex, Result};
#[cfg(not(rv_scanner))]
use super::literals;
use std::borrow::Cow;
#[cfg(not(rv_scanner))]
use std::fmt::Write as _;

const MAX_DEPTH: usize = 24;

// An ordinary string inside { ... } belongs to the expression scanner,
// including its escapes. Hide the whole string from the outer scanner,
// preserving every byte offset. The formatter needs the same boundaries.
pub(super) fn outer(source: &str) -> Cow<'_, str> {
    if !source.contains("f\"") {
        return Cow::Borrowed(source);
    }
    mask_strings(source)
}

#[cfg(rv_scanner)]
fn mask_strings(source: &str) -> Cow<'_, str> {
    let spans = super::scanner::rv_nested_strings(source.as_bytes().into(), MAX_DEPTH as u64);
    if spans.as_slice().is_empty() {
        return Cow::Borrowed(source);
    }
    let mut bytes = source.as_bytes().to_vec();
    for span in spans.as_slice() {
        bytes[span.p_start as usize..span.p_end as usize].fill(b' ');
    }
    Cow::Owned(String::from_utf8(bytes).expect("masked whole strings"))
}

#[cfg(not(rv_scanner))]
fn mask_strings(source: &str) -> Cow<'_, str> {
    let mut masked = None;
    let mut pos = 0;
    let bytes = source.as_bytes();
    while let Some(&ch) = bytes.get(pos) {
        match ch {
            b'/' if bytes.get(pos + 1) == Some(&b'/') => {
                pos += bytes[pos..]
                    .iter()
                    .position(|b| *b == b'\n')
                    .unwrap_or(bytes.len() - pos);
            }
            b'"' => match string_end(source, pos, 0, &mut masked) {
                Some(end) => pos = end,
                None => break,
            },
            _ => pos += 1,
        }
    }
    match masked {
        Some(bytes) => Cow::Owned(String::from_utf8(bytes).expect("masked whole strings")),
        None => Cow::Borrowed(source),
    }
}

#[cfg(not(rv_scanner))]
fn string_end(
    source: &str,
    quote: usize,
    depth: usize,
    masked: &mut Option<Vec<u8>>,
) -> Option<usize> {
    let bytes = source.as_bytes();
    let interpolated = source[..quote]
        .strip_suffix('f')
        .is_some_and(|prefix| !prefix.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_'));
    let mut chars = source[quote + 1..].chars();
    let mut braces = 0;
    let mut legacy = false;
    let mut slash = false;
    loop {
        let pos = source.len() - chars.as_str().len();
        let ch = chars.next()?;
        if ch == '\n' {
            return None;
        }
        if ch == '"' {
            if braces == 0 || legacy {
                return Some(pos + 1);
            }
            // The recursive scanner enforces the same limit on expansion.
            if depth >= MAX_DEPTH {
                return None;
            }
            let end = string_end(source, pos, depth + 1, masked)?;
            if depth == 0 {
                masked.get_or_insert_with(|| bytes.to_vec())[pos..end].fill(b' ');
            }
            chars = source[end..].chars();
            continue;
        }
        let escaped = ch == '\\';
        if !interpolated {
            if escaped {
                chars.next()?;
            }
            continue;
        }
        // Only locate boundaries here. The expression scanner reports an
        // invalid escape at the nested string, not at the outer literal.
        let ch = if escaped {
            literals::escape(&mut chars).unwrap_or('\0')
        } else {
            ch
        };
        if braces == 0 {
            if ch == '{' && !escaped {
                if chars.as_str().starts_with('{') {
                    chars.next();
                } else {
                    braces = 1;
                }
            }
        } else if legacy {
            // In the original spelling \"...\" an escape has two layers.
            if !slash && ch == '"' {
                legacy = false;
            }
            slash = !slash && ch == '\\';
        } else {
            match ch {
                '"' => legacy = true,
                '{' => braces += 1,
                '}' => braces -= 1,
                _ => {}
            }
        }
    }
}

pub(super) fn tokens(source: &str, starts: &mut Vec<usize>) -> Result<Vec<String>> {
    scan(source, starts, 0)
}

#[cfg(rv_scanner)]
fn scan(source: &str, starts: &mut Vec<usize>, depth: usize) -> Result<Vec<String>> {
    use super::scanner::{rv_FieldWrite as Field, rv_TextToken as Token, rv_field_text,
                         rv_field_tokens, rv_text_tokens};
    let masked = outer(source);
    let words = lex(&masked, starts)?;
    if !source.contains("f\"") { return Ok(words); }
    let mut output = Vec::with_capacity(words.len());
    let mut input = words.into_iter().zip(std::mem::take(starts));
    rv_text_tokens(
        depth as u64, MAX_DEPTH as u64,
        || input.next().map(|(word, start)| (word, start as u64)),
        |at| source.as_bytes().get(at as usize) == Some(&b'"'),
        |token| {
            match token {
                Token::v_Word(at, word) => {
                    starts.push(at as usize);
                    output.push(word);
                }
                Token::v_Prefix(at) => {
                    starts.push(at as usize);
                    output.push("@text".into());
                }
                Token::v_Expand(first) => {
                    let body = rv_field_text(
                        first,
                        |at| masked.as_bytes().get(at as usize).map_or(256, |&c| u64::from(c)),
                        |start, end, restore| {
                            let input = if restore { source } else { &masked };
                            input[start as usize..end as usize].to_owned()
                        },
                    )?;
                    rv_field_tokens(
                        body, |at| source.as_bytes()[at as usize] == b'\\',
                        |word| std::sync::Arc::from(word.as_bytes()),
                        |item| {
                            match item {
                                Field::v_Start(at) => starts.push(at as usize),
                                Field::v_Word(word) => output.push(word),
                                Field::v_Literal(at, text) => {
                                    starts.push(at as usize);
                                    output.push(format!("{text:?}"));
                                }
                                Field::v_Expression(expression, first, locations) => {
                                    let mut offsets = Vec::new();
                                    let result = scan(&expression, &mut offsets, depth + 1);
                                    starts.extend(offsets.into_iter().map(|i| {
                                        locations.as_slice()[first as usize + i] as usize
                                    }));
                                    let words = result?;
                                    let present = !words.is_empty();
                                    output.extend(words);
                                    return Ok(present);
                                }
                            }
                            Ok(true)
                        },
                    )?;
                }
            }
            Ok(())
        },
    )?;
    Ok(output)
}

#[cfg(not(rv_scanner))]
fn scan(source: &str, starts: &mut Vec<usize>, depth: usize) -> Result<Vec<String>> {
    let masked = outer(source);
    let words = lex(&masked, starts)?;
    if !source.contains("f\"") {
        return Ok(words);
    }
    let mut input = words.into_iter().zip(std::mem::take(starts));
    let mut output = Vec::new();
    while let Some((word, offset)) = input.next() {
        starts.push(offset);
        if word != "f" || source.as_bytes().get(offset + 1) != Some(&b'"') {
            output.push(word);
            continue;
        }
        if depth >= MAX_DEPTH {
            return Err("interpolated text is nested too deeply".into());
        }
        let (_, quote) = input.next().ok_or("missing interpolated text")?;
        // These delimiters cannot be written as ordinary RustV tokens. A
        // field containing a comma or stray ')' cannot escape its expression.
        output.push("@text".into());
        expand(source, &masked, quote + 1, depth, &mut output, starts)?;
    }
    Ok(output)
}

#[cfg(not(rv_scanner))]
fn expand(
    source: &str,
    masked: &str,
    start: usize,
    depth: usize,
    output: &mut Vec<String>,
    starts: &mut Vec<usize>,
) -> Result<()> {
    // Map every decoded byte back to its original source character. In
    // particular, \u{7b} is a literal brace and \" can quote a field value.
    let mut chars = masked[start..].chars();
    let mut text = String::new();
    let mut locations = Vec::new();
    loop {
        let offset = source.len() - chars.as_str().len();
        let ch = match chars.next() {
            Some('"') => {
                locations.push(offset);
                break;
            }
            Some('\\') => literals::escape(&mut chars)?,
            Some(ch) => ch,
            None => return Err("unterminated interpolated text".into()),
        };
        text.push(ch);
        locations.resize(text.len(), offset);
    }
    let bytes = text.as_bytes();
    let escaped = |i: usize| source.as_bytes()[locations[i]] == b'\\';
    let mut literal = String::new();
    let mut pos = 0;
    let mut piece = 0;
    while pos < bytes.len() {
        let ch = bytes[pos];
        if !matches!(ch, b'{' | b'}') || escaped(pos) {
            pos += 1;
            continue;
        }
        literal.push_str(&text[piece..pos]);
        if bytes.get(pos + 1) == Some(&ch) && !escaped(pos + 1) {
            literal.push(char::from(ch));
            pos += 2;
            piece = pos;
            continue;
        }
        if !literal.is_empty() {
            output.push(format!("{literal:?}"));
            starts.push(locations[piece]);
            literal.clear();
        }
        starts.push(locations[pos]);
        if ch == b'}' {
            return Err("unmatched } in interpolated text. Write }} for a literal brace".into());
        }
        output.push("@{".into());
        pos += 1;
        let bounds = field_end(bytes, pos);
        let (end, format) = bounds.ok_or("unclosed field in interpolated text")?;
        let expression_end = format.unwrap_or(end);
        let mut offsets = Vec::new();
        let mut expression = Cow::Borrowed(&text[pos..expression_end]);
        if !std::ptr::eq(source, masked) {
            // Only restore bytes hidden from the outer scanner. Existing
            // escaped field expressions keep their decoded bytes.
            let mut raw = expression.as_bytes().to_vec();
            for (byte, &at) in raw.iter_mut().zip(&locations[pos..expression_end]) {
                if masked.as_bytes()[at] != source.as_bytes()[at] {
                    *byte = source.as_bytes()[at];
                }
            }
            expression = Cow::Owned(String::from_utf8(raw).expect("restored whole strings"));
        }
        let fields = scan(&expression, &mut offsets, depth + 1);
        starts.extend(offsets.into_iter().map(|n| locations[pos + n]));
        let fields = fields?;
        if fields.is_empty() {
            return Err("expected an expression inside the interpolation braces".into());
        }
        output.extend(fields);
        if let Some(colon) = format {
            starts.push(locations[colon]);
            let spec = format_spec(&text[colon + 1..end])?;
            output.push(format!("@:{spec}"));
        }
        output.push("@}".into());
        starts.push(locations[end]);
        pos = end + 1;
        piece = pos;
    }
    literal.push_str(&text[piece..]);
    if !literal.is_empty() {
        output.push(format!("{literal:?}"));
        starts.push(locations[piece]);
    }
    output.push("@end".into());
    starts.push(locations[text.len()]);
    Ok(())
}

// Braces in strings and line comments belong to the expression's scanner.
// Nested blocks support ordinary if, match and record update expressions.
#[cfg(not(rv_scanner))]
fn field_end(bytes: &[u8], mut i: usize) -> Option<(usize, Option<usize>)> {
    let mut depth = 0;
    let mut arguments = 0usize;
    let mut quoted = false;
    let mut format = None;
    while let Some(&ch) = bytes.get(i) {
        match ch {
            b'\\' if quoted => i += 1,
            b'"' => quoted = !quoted,
            _ if quoted => {}
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i += bytes[i..].iter().position(|b| *b == b'\n')?;
            }
            b':' if bytes.get(i + 1) == Some(&b':') => i += 1,
            b'(' | b'[' => arguments += 1,
            b')' | b']' => arguments = arguments.saturating_sub(1),
            b':' if depth == 0 && arguments == 0 && format.is_none() => format = Some(i),
            b'{' => depth += 1,
            b'}' if depth == 0 => return Some((i, format)),
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

// A single fill character can precede alignment. Exclude the field and
// literal delimiters. The surrounding string scanner owns those bytes.
#[cfg(not(rv_scanner))]
fn alignment(spec: &str) -> (&str, &str) {
    let mut chars = spec.chars();
    let Some(first) = chars.next() else { return ("", spec); };
    let aligned = |c| matches!(c, '<' | '^' | '>');
    if chars.next().is_some_and(aligned)
        && !first.is_control() && !matches!(first, '{' | '}' | ':' | '"' | '\\')
    {
        spec.split_at(first.len_utf8() + 1)
    } else if aligned(first) {
        spec.split_at(1)
    } else {
        ("", spec)
    }
}

// Only canonical static widths, precisions and numeric styles may reach
// a Rust format literal. No argument numbers, dynamic widths or nested fields.
#[cfg(not(rv_scanner))]
fn format_spec(spec: &str) -> Result<String> {
    let (align, tail) = alignment(spec);
    let body = seed_format_tail(tail, !align.is_empty())?;
    Ok(format!("{align}{body}"))
}

#[cfg(not(rv_scanner))]
fn seed_format_tail(spec: &str, aligned: bool) -> Result<String> {
    let invalid = "invalid interpolation format. Try :04, :>8, :.2 or :06X";
    let (flag, rest) = match spec.as_bytes().first() {
        Some(b'+' | b'#') => (&spec[..1], &spec[1..]),
        _ => ("", spec),
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (width, style) = rest.split_at(digits);
    if width.is_empty() && (aligned || spec.is_empty()) {
        return Err(invalid.into());
    }
    let mut result = String::from(flag);
    if !width.is_empty() {
        if width.starts_with('0') {
            if aligned {
                return Err("choose either alignment or zero padding in an interpolation field".into());
            }
            result.push('0');
        }
        let size = width.parse::<u16>().ok().filter(|n| (1..=1024).contains(n))
            .ok_or("interpolation width must be between 1 and 1024")?;
        result.push_str(&size.to_string());
    }
    let base = style.starts_with(['x', 'X', 'o', 'b']);
    if flag == "#" && !base {
        return Err("the # prefix needs a binary, octal or hexadecimal format".into());
    }
    if flag == "+" && base {
        return Err("the + sign needs a decimal format".into());
    }
    if let Some(tail) = style.strip_prefix('.') {
        let places = tail.strip_suffix(['e', 'E', 'f', '%']).unwrap_or(tail);
        if places.is_empty() || !places.bytes().all(|b| b.is_ascii_digit()) {
            return Err("interpolation precision needs digits after the decimal point, as in :.2".into());
        }
        let precision = places.parse::<u8>().ok().filter(|n| *n <= 20)
            .ok_or("interpolation precision must be between 0 and 20")?;
        result.push('.');
        result.push_str(&precision.to_string());
        if tail.ends_with(['e', 'E', '%']) {
            result.push_str(&tail[places.len()..]);
        }
    } else if style == "%" {
        result.push_str(".0%");
    } else if matches!(style, "" | "b" | "o" | "x" | "X") {
        result.push_str(style);
    } else {
        return Err(invalid.into());
    }
    Ok(result)
}

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
pub(super) enum Field {
    Display,
    Signed,
    Integer,
    Float,
}

#[cfg(not(rv_scanner))]
impl Field {
    pub(super) fn problem(self, name: &str) -> Option<&'static str> {
        let integer = matches!(name, "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32");
        let float = matches!(name, "f32" | "f64");
        match self {
            Self::Integer if !integer => Some("binary, octal and hexadecimal formats need an integer"),
            Self::Float if !float => Some("interpolation precision needs f32 or f64"),
            Self::Signed if !integer && !float => Some("the + sign needs a number"),
            Self::Display if !integer && !float && !matches!(name, "text" | "bool") =>
                Some("interpolation requires text, a number or a boolean"),
            _ => None,
        }
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn append_piece(out: &mut String, value: String, literal: bool) {
    if literal {
        write!(out, "output.push_str({value});").unwrap();
    } else {
        write!(out, "RvTextPart::append_to({value}, &mut output);").unwrap();
    }
}

// Field expressions may suspend, return or have side effects. Bind the
// converted value once before passing formatting arguments to write!.
#[cfg(not(rv_scanner))]
pub(super) fn formatted(out: &mut String, field: String, spec: &str) -> Field {
    let (align, tail) = alignment(spec);
    let mut setup = String::from("{ use ::std::fmt::Write as _; ");
    let requirement = if tail.contains('.') {
        Field::Float
    } else if tail.ends_with(['x', 'X', 'o', 'b']) {
        Field::Integer
    } else if tail.starts_with('+') {
        Field::Signed
    } else {
        Field::Display
    };
    let (value, literal) = if let Some(percent) = tail.strip_suffix('%') {
        let (prefix, precision) = percent.split_once('.').unwrap();
        let width = prefix.trim_start_matches('+');
        let sign = &prefix[..prefix.len() - width.len()];
        let value = format!("(RvFloatPart::decimal({field}) * 100.0f64)");
        // Numeric padding belongs inside the sign. Otherwise align the
        // whole spelling, including the percent symbol.
        if width.starts_with('0') {
            let digits = width.parse::<usize>().unwrap() - 1;
            (value, format!("{{:{sign}0{digits}.{precision}}}%"))
        } else if width.is_empty() {
            (value, format!("{{:{sign}.{precision}}}%"))
        } else {
            let value = format!("format!(\"{{:{sign}.{precision}}}%\", {value})");
            let align = if align.is_empty() { ">" } else { align };
            (value, format!("{{:{align}{width}}}"))
        }
    } else {
        let value = match requirement {
            Field::Float => format!("RvFloatPart::decimal({field})"),
            Field::Integer => format!("RvIntegerPart::integer({field})"),
            Field::Signed => {
                setup.push_str("fn signed<T: RvNumber>(value: T) -> T { value } ");
                format!("RvTextPart::display(signed({field}))")
            }
            Field::Display => format!("RvTextPart::display({field})"),
        };
        (value, format!("{{:{spec}}}"))
    };
    write!(out, "{setup}let part = {value}; write!(output, {literal:?}, part).unwrap(); }}").unwrap();
    requirement
}
