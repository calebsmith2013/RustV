use rustv_std::RvSlice;

#[path = "text_segments.rs"]
mod segments;
pub use segments::{
    rv_identifier_words, rv_iter_lines, rv_iter_split, rv_iter_words, rv_lines,
    rv_split_delimiters, Lines, Split, Words,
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

#[derive(Clone)]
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
    value.chars().any(|ch| ch.is_control() && !allowed.contains(ch))
}
pub async fn rv_trim_end(value: String) -> String {
    value.trim_end().to_owned()
}
pub async fn rv_trim_ascii_identifier(value: String, extra: String) -> String {
    value
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && !extra.contains(ch))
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
    if width == 0 || width > value.len() {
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
    codepoints
        .elements()
        .filter_map(|n| u32::try_from(n).ok().and_then(char::from_u32))
        .any(|c| value.contains(c))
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
/// Parse directly at the requested precision. Reject overflow and IEEE
/// non-finite spellings so the result can be serialized as a JSON number.
pub async fn rv_parse_f32(value: String) -> Option<f32> {
    value.parse::<f32>().ok().filter(|n| n.is_finite())
}
pub async fn rv_parse_f64(value: String) -> Option<f64> {
    value.parse::<f64>().ok().filter(|n| n.is_finite())
}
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
pub async fn rv_alphanumeric(value: String) -> String {
    value.chars().filter(|c| c.is_alphanumeric()).collect()
}
