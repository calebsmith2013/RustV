// SPDX-License-Identifier: GPL-3.0-only
//! Share Unicode, literal and number formatting rules with the native SDK.
use super::{integers, number, real, text, Reply, MAX_ITEMS, MAX_TEXT};
use crate::{text_ops as strings, RvList};
use serde_json::{json, Value};

fn items(values: RvList<String>) -> Reply {
    if values.len() > MAX_ITEMS {
        return Err("collection is too large for the playground".into());
    }
    Ok(json!(values.into_vec()))
}

pub(super) async fn dispatch(op: &str, args: &Value) -> Reply {
    let (a, b, c) = (&args[1], &args[2], &args[3]);
    match op {
        "text.alnum_count" => Ok(json!(strings::rv_alnum_count(text(a)?).await)),
        "text.alphanumeric" => Ok(json!(strings::rv_alphanumeric(text(a)?).await)),
        "text.clean_lines" => Ok(json!(strings::rv_clean_lines(text(a)?, number(b)?).await)),
        "text.contains_any" => Ok(json!(
            strings::rv_contains_any(text(a)?, integers(b)?).await
        )),
        "text.trim_start" => Ok(json!(strings::rv_trim_start(text(a)?).await)),
        "text.dedent" => Ok(json!(strings::rv_dedent(text(a)?).await)),
        "text.wrap" => items(strings::rv_wrap(text(a)?, number(b)?).await?),
        "text.debug_literal" => Ok(json!(strings::rv_debug_literal(text(a)?).await)),
        "text.identifier_words" => items(strings::rv_identifier_words(text(a)?).await),
        "text.portable_name" => Ok(json!(strings::rv_portable_name(text(a)?).await)),
        "text.split_delimiters" => items(strings::rv_split_delimiters(text(a)?, text(b)?).await),
        "text.strip_extension" => Ok(json!(strings::rv_strip_extension(text(a)?).await)),
        "text.trim_ascii_identifier" => Ok(json!(
            strings::rv_trim_ascii_identifier(text(a)?, text(b)?).await
        )),
        "text.trim_end_slashes" => Ok(json!(strings::rv_trim_end_slashes(text(a)?).await)),
        "text.truncate_utf8" => Ok(json!(strings::rv_truncate_utf8(text(a)?, number(b)?).await)),
        "text.char_windows" => {
            let value = text(a)?;
            let width = number(b)?;
            let limit = number(c)?;
            // Overlap can turn a small input into a quadratic amount of
            // output. Bound both the list and the copies before allocating.
            let len = value.chars().count() as u64;
            if width == 0 || width > len || limit == 0 {
                return Ok(json!([]));
            }
            let count = limit.min(len - width + 1);
            if count > MAX_ITEMS as u64 || width * count > MAX_TEXT as u64 {
                return Err(
                    "text.char_windows exceeds the playground limit. Use a smaller width or limit."
                        .into(),
                );
            }
            items(strings::rv_char_windows(value, width, count).await)
        }
        "text.escape_html" => Ok(json!(strings::rv_escape_html(text(a)?).await)),
        // Parse exactly once at f32 precision. Widen before transport so
        // JavaScript receives the exact binary value, including signed zero.
        "text.parse_f32" => Ok(json!(strings::rv_parse_f32(text(a)?)
            .await
            .map(|x| f64::from(x).to_string()))),
        "text.parse_f64" => Ok(json!(strings::rv_parse_f64(text(a)?)
            .await
            .map(|x| x.to_string()))),
        "text.fixed" => Ok(json!(strings::rv_fixed(real(a)?, number(b)?).await?)),
        "text.scientific" => Ok(json!(strings::rv_scientific(real(a)?, number(b)?).await?)),
        "text.decimal" => Ok(json!(strings::rv_decimal(real(a)?).await)),
        _ => Err(format!("unknown text operation {op}")),
    }
}
