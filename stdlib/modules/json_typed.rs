// SPDX-License-Identifier: GPL-3.0-only
// Included by json.rs in the native and compiled WebAssembly runtimes.

fn append_field(path: &mut String, key: &str) {
    let mut chars = key.chars();
    if chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
    {
        path.push('.');
        path.push_str(key);
    } else {
        path.push('[');
        path.push_str(&serde_json::to_string(key).unwrap());
        path.push(']');
    }
}

fn expected_kind(raw: &str) -> &str {
    match raw {
        "u64" => "int",
        "a string" | "string" => "text",
        "a boolean" | "boolean" => "bool",
        "a sequence" => "list",
        "a map" => "map",
        "unit" => "null",
        _ => raw.strip_prefix("struct rv_").unwrap_or(raw),
    }
}

fn typed_error(prefix: &str, error: serde_path_to_error::Error<serde_json::Error>) -> String {
    use serde_path_to_error::Segment;
    let mut path = prefix.to_owned();
    for segment in error.path() {
        match segment {
            Segment::Seq { index } => path.push_str(&format!("[{index}]")),
            Segment::Map { key } => append_field(&mut path, key),
            Segment::Enum { variant } => append_field(&mut path, variant),
            Segment::Unknown => (),
        }
    }
    let cause = error.inner();
    let location = if cause.line() == 0 {
        String::new()
    } else {
        format!(" at line {} column {}", cause.line(), cause.column())
    };
    let message = cause.to_string();
    let message = message.strip_suffix(&location).unwrap_or(&message);
    for label in ["missing field `", "duplicate field `"] {
        if let Some(name) = message
            .strip_prefix(label)
            .and_then(|s| s.strip_suffix('`'))
        {
            append_field(&mut path, name);
        }
    }
    if let Some((actual, wanted)) = message.rsplit_once(", expected ") {
        let actual = actual
            .strip_prefix("invalid type: ")
            .or_else(|| actual.strip_prefix("invalid value: "))
            .unwrap_or(actual);
        let kind = match actual.split_whitespace().next() {
            Some("string") => "text",
            Some("boolean") => "bool",
            Some("integer") => "integer",
            Some("floating") => "float",
            Some("sequence") => "list",
            Some("map") => "object",
            Some("unit") => "null",
            _ => actual,
        };
        return format!(
            "{path}: expected {}, found {kind}{location}",
            expected_kind(wanted)
        );
    }
    format!("{path}: {message}{location}")
}

fn decode_json<T: serde::de::DeserializeOwned>(bytes: &[u8], path: &str) -> Result<T, String> {
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let value = serde_path_to_error::deserialize(&mut decoder).map_err(|e| typed_error(path, e))?;
    // Deserializing a single T on its own would silently accept trailing input.
    decoder.end().map_err(|error| format!("{path}: {error}"))?;
    Ok(value)
}

pub async fn rv_decode_bytes<T: serde::de::DeserializeOwned>(
    bytes: std::sync::Arc<[u8]>,
) -> Result<T, String> {
    decode_json(&bytes, "$")
}

pub async fn rv_pointer_text(parts: super::RvList<String>) -> String {
    let mut pointer = String::new();
    for part in parts.as_slice() {
        pointer.push('/');
        pointer.push_str(&part.replace('~', "~0").replace('/', "~1"));
    }
    pointer
}

fn pointer_parts(pointer: &str) -> Result<Vec<String>, String> {
    if pointer.is_empty() {
        return Ok(vec![]);
    }
    let tail = pointer
        .strip_prefix('/')
        .ok_or("JSON pointer must be empty or start with /")?;
    tail.split('/')
        .map(|part| {
            let mut key = String::new();
            let mut chars = part.chars();
            while let Some(c) = chars.next() {
                key.push(if c != '~' {
                    c
                } else {
                    match chars.next() {
                        Some('0') => '~',
                        Some('1') => '/',
                        _ => return Err("JSON pointer escape must be ~0 or ~1".into()),
                    }
                });
            }
            Ok(key)
        })
        .collect()
}

pub async fn rv_pointer_parts(pointer: String) -> Result<super::RvList<String>, String> {
    pointer_parts(&pointer).map(super::RvList::new)
}

fn array_index(key: &str) -> Option<usize> {
    if key.starts_with('+') || (key.starts_with('0') && key.len() > 1) {
        return None;
    }
    key.parse().ok()
}

fn walk_json<'a>(mut value: &'a Value, parts: &[String]) -> Result<(&'a Value, String), String> {
    let mut path = "$".to_owned();
    for key in parts {
        if let Some(items) = value.as_array() {
            let index =
                array_index(key).ok_or_else(|| format!("{path}: expected an array index"))?;
            path.push_str(&format!("[{index}]"));
            value = items
                .get(index)
                .ok_or_else(|| format!("{path}: array index out of bounds"))?;
        } else {
            append_field(&mut path, key);
            value = value
                .get(key)
                .ok_or_else(|| format!("{path}: missing JSON field"))?;
        }
    }
    Ok((value, path))
}

pub async fn rv_decode_at<T: serde::de::DeserializeOwned>(
    value: Value,
    pointer: String,
) -> Result<T, String> {
    let (item, path) = walk_json(&value, &pointer_parts(&pointer)?)?;
    serde_path_to_error::deserialize(item).map_err(|e| typed_error(&path, e))
}

pub async fn rv_replace_at(
    mut value: Value,
    pointer: String,
    replacement: Value,
) -> Result<Value, String> {
    let parts = pointer_parts(&pointer)?;
    walk_json(&value, &parts)?;
    *value.pointer_mut(&pointer).ok_or("missing JSON value")? = replacement;
    Ok(value)
}

pub async fn rv_remove_at(mut value: Value, pointer: String) -> Result<Value, String> {
    let mut parts = pointer_parts(&pointer)?;
    walk_json(&value, &parts)?;
    let last = parts.pop().ok_or("cannot remove the JSON root")?;
    let (parent, _) = pointer
        .rsplit_once('/')
        .ok_or("expected a nonempty pointer")?;
    match value.pointer_mut(parent) {
        Some(Value::Object(fields)) => {
            fields.remove(&last);
        }
        Some(Value::Array(items)) => {
            items.remove(array_index(&last).ok_or("expected an array index")?);
        }
        _ => return Err("expected a JSON object or array".into()),
    }
    Ok(value)
}
