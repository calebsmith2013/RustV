use rustv_std::RvSlice;

#[path = "text_storage.rs"]
mod storage;
pub use storage::*;

#[path = "text_segments.rs"]
mod segments;
pub use segments::{
    rv_iter_trimmed_lines, TrimmedLines,
    rv_identifier_words, rv_iter_codepoints, rv_iter_lines, rv_iter_lowercase, rv_iter_split,
    rv_iter_uppercase, rv_iter_words, rv_lines, rv_split_delimiters, Codepoints, Lines, Lowercase,
    Split, Uppercase, Words,
};

pub async fn rv_debug_literal(value: String) -> String {
    format!("{value:?}")
}

/// Escape plain text for HTML text nodes and quoted attribute values.
pub async fn rv_escape_html(value: String) -> String {
    if !value.bytes().any(|b| matches!(b, b'&' | b'<' | b'>' | b'"' | b'\'')) {
        return value;
    }
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitPair {
    pub p_first: String,
    pub p_second: String,
}

pub async fn rv_rsplit_once(value: String, separator: String) -> Option<SplitPair> {
    value
        .rsplit_once(&separator)
        .map(|(first, second)| SplitPair {
            p_first: first.into(),
            p_second: second.into(),
        })
}

pub async fn rv_find(value: String, needle: String) -> Option<u64> {
    value.find(&needle).map(|offset| offset as u64)
}

pub async fn rv_rfind(value: String, needle: String) -> Option<u64> {
    value.rfind(&needle).map(|offset| offset as u64)
}

pub async fn rv_get_range(
    value: String,
    start: u64,
    end: Option<u64>,
    inclusive: bool,
) -> Option<String> {
    value.get_range(start, end, inclusive)
}

pub async fn rv_first_segment(value: String, separator: String) -> String {
    match value.split_once(&separator) {
        Some((prefix, _)) => prefix.to_owned(),
        None => value,
    }
}

pub async fn rv_last_segment(value: String, separator: String) -> String {
    value.rsplit(&separator).next().unwrap_or_default().into()
}

pub async fn rv_has_control(value: String) -> bool {
    value.chars().any(char::is_control)
}
pub async fn rv_has_control_except(value: String, allowed: String) -> bool {
    // Usually the exception list is just a tab or newline. A long list
    // should still take linear time even when every character is allowed.
    if allowed.len() <= 8 {
        return value.chars().any(|ch| ch.is_control() && !allowed.contains(ch));
    }
    let mut exceptions = [false; 0xa0]; // C0, DEL and C1
    for ch in allowed.chars().filter(|c| c.is_control()) {
        exceptions[ch as usize] = true;
    }
    value.chars().any(|ch| ch.is_control() && !exceptions[ch as usize])
}
pub async fn rv_trim_end(value: String) -> String {
    value.trim_end().to_owned()
}
pub async fn rv_trim_ascii_identifier(value: String, extra: String) -> String {
    let keep = segments::characters(&extra);
    value
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && !keep(ch))
        .to_owned()
}
pub async fn rv_truncate_utf8(mut value: String, bytes: u64) -> String {
    if let Ok(mut end) = usize::try_from(bytes) {
        if end < value.len() {
            while !value.is_char_boundary(end) {
                end -= 1;
            }
            value.truncate(end);
        }
    }
    value
}
pub async fn rv_char_count(value: String) -> u64 {
    value.chars().count() as u64
}

pub async fn rv_repeat(value: String, count: u64) -> String {
    if value.is_empty() || count == 1 {
        return value;
    }
    value.repeat(usize::try_from(count).expect("repeat count exceeds platform size"))
}

pub async fn rv_byte_len(value: String) -> u64 {
    value.len() as u64
}

/// Sliding windows of Unicode scalar values, capped before allocating the result.
pub async fn rv_char_windows(value: String, width: u64, limit: u64) -> super::RvList<String> {
    let width = usize::try_from(width).unwrap_or(usize::MAX);
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if limit == 0 || width == 0 || width > value.len() {
        return super::RvList::new(Vec::new());
    }
    let chars: Vec<char> = value
        .chars()
        .take(width.saturating_add(limit.saturating_sub(1)))
        .collect();
    super::RvList::new(
        chars
            .windows(width)
            .take(limit)
            .map(|w| w.iter().collect())
            .collect(),
    )
}
pub async fn rv_ascii_hex(value: String) -> bool {
    value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub async fn rv_ascii_digits(value: String) -> bool {
    value.bytes().all(|b| b.is_ascii_digit())
}

pub async fn rv_contains_any(value: String, codepoints: super::RvList<u64>) -> bool {
    let mut wanted = codepoints.elements().filter_map(scalar);
    if codepoints.len() <= 4 {
        return wanted.any(|ch| value.contains(ch));
    }
    let lookup: std::collections::HashSet<_> = wanted.collect();
    value.chars().any(|ch| lookup.contains(&ch))
}
pub async fn rv_ascii_lower(value: String) -> String {
    value.to_ascii_lowercase()
}
pub async fn rv_ends_with(value: String, suffix: String) -> bool {
    value.ends_with(&suffix)
}
pub async fn rv_starts_with(value: String, prefix: String) -> bool {
    value.starts_with(&prefix)
}
pub async fn rv_strip_extension(value: String) -> String {
    value
        .rsplit_once('.')
        .map_or(value.as_str(), |x| x.0)
        .into()
}

pub async fn rv_clean_lines(input: String, max_blank: u64) -> String {
    let normalized = input
        .replace("\r\n", "\n")
        .chars()
        .map(|c| match c {
            '\r' | '\x0c' => '\n',
            '\n' | '\t' => c,
            _ if c.is_control() => ' ',
            _ => c,
        })
        .collect::<String>();
    let mut result = String::with_capacity(normalized.len());
    let mut blank = 0;
    for line in normalized.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > max_blank {
                continue;
            }
        } else {
            blank = 0
        }
        result.push_str(line);
        result.push('\n');
    }
    result.trim().to_string()
}
pub async fn rv_nonspace_count(value: String) -> u64 {
    value.chars().filter(|c| !c.is_whitespace()).count() as u64
}
pub async fn rv_alnum_count(value: String) -> u64 {
    value.chars().filter(|c| c.is_alphanumeric()).count() as u64
}
pub async fn rv_split_once(
    value: String,
    separator: String,
) -> Result<super::RvList<String>, String> {
    value
        .split_once(&separator)
        .map(|(a, b)| super::RvList::new(vec![a.into(), b.into()]))
        .ok_or_else(|| format!("missing separator {separator:?}"))
}
pub async fn rv_strip_prefix(value: String, prefix: String) -> Option<String> {
    value.strip_prefix(&prefix).map(str::to_owned)
}
pub async fn rv_strip_suffix(value: String, suffix: String) -> Option<String> {
    value.strip_suffix(&suffix).map(str::to_owned)
}
pub async fn rv_parse_u64(value: String) -> Option<u64> {
    value.parse().ok()
}
#[path = "decimal.rs"]
mod decimal;
pub use decimal::{rv_decimal, rv_fixed, rv_parse_f32, rv_parse_f64, rv_scientific};
pub async fn rv_strip_edges(
    value: String,
    prefix: String,
    suffix: String,
) -> Result<String, String> {
    value
        .strip_prefix(&prefix)
        .and_then(|s| s.strip_suffix(&suffix))
        .map(str::to_owned)
        .ok_or_else(|| "unexpected string boundaries".into())
}
pub async fn rv_portable_name(value: String) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}
pub async fn rv_trim_end_slashes(value: String) -> String {
    value.trim_end_matches('/').to_string()
}
pub async fn rv_trim(value: String) -> String {
    value.trim().into()
}
pub async fn rv_lower(value: String) -> String {
    value.to_lowercase()
}
pub async fn rv_upper(value: String) -> String {
    value.to_uppercase()
}
pub async fn rv_alphanumeric(value: String) -> String {
    value.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Convert an unsigned integer to a single Unicode scalar.
pub async fn rv_from_codepoint(value: u64) -> Option<String> {
    char::from_u32(value.try_into().ok()?).map(|ch| ch.to_string())
}

pub async fn rv_codepoint(value: String) -> Option<u64> {
    let mut chars = value.chars();
    let ch = chars.next()?;
    chars.next().is_none().then_some(ch as u64)
}

// Include the caret after the last scalar. Check before converting a RustV
// int to usize, including on the 32-bit WebAssembly target.
fn boundary(value: &str, index: u64) -> Option<usize> {
    if index > value.len() as u64 {
        return None;
    }
    value
        .char_indices()
        .map(|(offset, _)| offset)
        .chain(std::iter::once(value.len()))
        .nth(index as usize)
}

fn scalar_range(value: &str, start: u64, end: u64) -> Option<std::ops::Range<usize>> {
    let count = end.checked_sub(start)?;
    let first = boundary(value, start)?;
    let rest = boundary(&value[first..], count)?;
    Some(first..first + rest)
}

pub async fn rv_char_offset(value: String, index: u64) -> Option<u64> {
    boundary(&value, index).map(|offset| offset as u64)
}

pub async fn rv_char_index(value: String, byte: u64) -> Option<u64> {
    let prefix = value.get(..usize::try_from(byte).ok()?)?;
    Some(prefix.chars().count() as u64)
}

pub async fn rv_char_at(value: String, index: u64) -> Option<String> {
    let start = boundary(&value, index)?;
    Some(value[start..].chars().next()?.to_string())
}

pub async fn rv_slice_chars(value: String, start: u64, end: u64) -> Option<String> {
    Some(value[scalar_range(&value, start, end)?].to_owned())
}

pub async fn rv_replace_chars(
    mut value: String,
    start: u64,
    end: u64,
    replacement: String,
) -> Option<String> {
    let range = scalar_range(&value, start, end)?;
    value.replace_range(range, &replacement);
    Some(value)
}

pub async fn rv_split_at_char(mut value: String, index: u64) -> Option<SplitPair> {
    let at = boundary(&value, index)?;
    let second = value.split_off(at);
    Some(SplitPair {
        p_first: value,
        p_second: second,
    })
}

pub async fn rv_take_chars(mut value: String, count: u64) -> String {
    if let Some(at) = boundary(&value, count) {
        value.truncate(at);
    }
    value
}

pub async fn rv_drop_chars(mut value: String, count: u64) -> String {
    if count == 0 {
        return value;
    }
    match boundary(&value, count) {
        Some(at) => value.split_off(at),
        None => String::new(),
    }
}

pub async fn rv_ellipsize(mut value: String, width: u64, mut marker: String) -> String {
    // Avoid counting the entire input for a short label.
    if boundary(&value, width).is_none_or(|end| end == value.len()) {
        return value;
    }
    if let Some(at) = boundary(&marker, width) {
        marker.truncate(at);
        return marker;
    }
    let keep = width - marker.chars().count() as u64;
    value.truncate(boundary(&value, keep).unwrap());
    value.push_str(&marker);
    value
}

pub async fn rv_codepoints(value: String) -> super::RvList<u64> {
    super::RvList::from_vec(value.chars().map(u64::from).collect())
}

fn scalar(value: u64) -> Option<char> {
    char::from_u32(value.try_into().ok()?)
}

pub async fn rv_from_codepoints(values: super::RvList<u64>) -> Option<String> {
    values.elements().map(scalar).collect()
}

pub async fn rv_is_whitespace(value: u64) -> bool {
    scalar(value).is_some_and(char::is_whitespace)
}

pub async fn rv_is_alphanumeric(value: u64) -> bool {
    scalar(value).is_some_and(char::is_alphanumeric)
}

pub async fn rv_parse_radix(value: String, radix: u64) -> Option<u64> {
    if !(2..=36).contains(&radix) {
        return None;
    }
    u64::from_str_radix(&value, radix as u32).ok()
}

/// Format an unsigned value with zero padding, keeping all significant digits.
pub async fn rv_radix(mut value: u64, base: u64, width: u64, upper: bool) -> Result<String, String> {
    if !(2..=36).contains(&base) || width > 4096 {
        return Err("expected a base from 2 to 36 and a width up to 4096".into());
    }
    let alphabet = if upper { b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ" }
                   else { b"0123456789abcdefghijklmnopqrstuvwxyz" };
    let mut digits = Vec::with_capacity((width as usize).max(16));
    loop {
        digits.push(alphabet[(value % base) as usize]);
        value /= base;
        if value == 0 { break; }
    }
    digits.resize(digits.len().max(width as usize), b'0');
    digits.reverse();
    Ok(String::from_utf8(digits).expect("digits are ASCII"))
}

pub async fn rv_trim_start(value: String) -> String {
    value.trim_start().to_owned()
}

/// Remove only the common ASCII indentation. A tab is not a run of spaces.
pub async fn rv_dedent(value: String) -> String {
    let mut prefix: Option<&str> = None;
    for line in value.lines().filter(|line| !line.trim().is_empty()) {
        let count = line.bytes().take_while(|b| matches!(b, b' ' | b'\t')).count();
        let indent = &line[..count];
        prefix = Some(match prefix {
            None => indent,
            Some(previous) => {
                let shared = previous.bytes().zip(indent.bytes()).take_while(|(a, b)| a == b).count();
                &indent[..shared]
            }
        });
    }
    let prefix = prefix.unwrap_or("");
    if prefix.is_empty() {
        return value;
    }
    let mut output = String::with_capacity(value.len());
    for line in value.split_inclusive('\n') {
        output.push_str(line.strip_prefix(prefix).unwrap_or(line));
    }
    output
}

/// Width counts Unicode scalars. Preserve hard breaks and split a word only
/// when the word itself cannot fit on an empty line.
pub async fn rv_wrap(value: String, width: u64) -> Result<super::RvList<String>, String> {
    if width == 0 {
        return Err("wrap width must be positive".into());
    }
    let mut output = Vec::new();
    for paragraph in value.split('\n') {
        let mut line = String::new();
        let mut used = 0u64;
        for word in paragraph.split_whitespace() {
            let length = word.chars().count() as u64;
            if used != 0 && length >= width - used {
                output.push(std::mem::take(&mut line));
                used = 0;
            }
            if used != 0 {
                line.push(' ');
                used += 1;
            }
            for ch in word.chars() {
                if used == width {
                    output.push(std::mem::take(&mut line));
                    used = 0;
                }
                line.push(ch);
                used += 1;
            }
        }
        output.push(line);
    }
    Ok(super::RvList::from_vec(output))
}
