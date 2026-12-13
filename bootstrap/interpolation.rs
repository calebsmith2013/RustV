// SPDX-License-Identifier: GPL-3.0-only
//! Both scanners supply the same literal tokens. Expand an adjacent f"..."
//! into literal pieces and *ordinary expression tokens* here, so the browser,
//! seed and self-hosted components share escaping and source locations.
use super::{lex, literals, Result};

pub(super) fn tokens(source: &str, starts: &mut Vec<usize>) -> Result<Vec<String>> {
    scan(source, starts, 0)
}

fn scan(source: &str, starts: &mut Vec<usize>, depth: usize) -> Result<Vec<String>> {
    let words = lex(source, starts)?;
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
        if depth >= 24 {
            return Err("interpolated text is nested too deeply".into());
        }
        let (_, quote) = input.next().ok_or("missing interpolated text")?;
        // These delimiters cannot be written as ordinary RustV tokens. A
        // field containing a comma or stray ')' cannot escape its expression.
        output.push("@text".into());
        expand(source, quote + 1, depth, &mut output, starts)?;
    }
    Ok(output)
}

fn expand(
    source: &str,
    start: usize,
    depth: usize,
    output: &mut Vec<String>,
    starts: &mut Vec<usize>,
) -> Result<()> {
    // Map every decoded byte back to its original source character. In
    // particular, \u{7b} is a literal brace and \" can quote a field value.
    let mut chars = source[start..].chars();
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
        let (end, format) = field_end(bytes, pos).ok_or("unclosed field in interpolated text")?;
        let expression_end = format.unwrap_or(end);
        let mut offsets = Vec::new();
        let fields = scan(&text[pos..expression_end], &mut offsets, depth + 1);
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
fn field_end(bytes: &[u8], mut i: usize) -> Option<(usize, Option<usize>)> {
    let mut depth = 0;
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
            b':' if depth == 0 && format.is_none() => format = Some(i),
            b'{' => depth += 1,
            b'}' if depth == 0 => return Some((i, format)),
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

// Parse the entire suffix before it can reach a Rust format string. No
// argument indexes, dynamic widths, nested fields or arbitrary fill bytes.
// Reconstruct a canonical, bounded token shared with the playground.
fn format_spec(spec: &str) -> Result<String> {
    let invalid = "invalid interpolation format. Try :04, :>8, :.2 or :06X";
    let (align, rest) = match spec.as_bytes().first() {
        Some(b'<' | b'>' | b'^') => (&spec[..1], &spec[1..]),
        _ => ("", spec),
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (width, style) = rest.split_at(digits);
    if width.is_empty() && (!align.is_empty() || style.is_empty()) {
        return Err(invalid.into());
    }
    let mut result = String::from(align);
    if !width.is_empty() {
        if width.starts_with('0') {
            if !align.is_empty() {
                return Err("choose either alignment or zero padding in an interpolation field".into());
            }
            result.push('0');
        }
        let size = width.parse::<u16>().ok().filter(|n| (1..=1024).contains(n))
            .ok_or("interpolation width must be between 1 and 1024")?;
        result.push_str(&size.to_string());
    }
    if let Some(tail) = style.strip_prefix('.') {
        let places = tail.strip_suffix(['e', 'E', 'f']).unwrap_or(tail);
        if places.is_empty() || !places.bytes().all(|b| b.is_ascii_digit()) {
            return Err("interpolation precision needs digits after the decimal point, as in :.2".into());
        }
        let precision = places.parse::<u8>().ok().filter(|n| *n <= 20)
            .ok_or("interpolation precision must be between 0 and 20")?;
        result.push('.');
        result.push_str(&precision.to_string());
        if tail.ends_with(['e', 'E']) {
            result.push_str(&tail[places.len()..]);
        }
    } else if matches!(style, "" | "b" | "o" | "x" | "X") {
        result.push_str(style);
    } else {
        return Err(invalid.into());
    }
    Ok(result)
}
