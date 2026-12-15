// SPDX-License-Identifier: GPL-3.0-only
#[cfg(feature = "full")]
pub use super::json_snapshot::{rv_read_zstd, rv_store_zstd};
include!("json_typed.rs");
include!("json_stream.rs");

pub async fn rv_decode<T: serde::de::DeserializeOwned>(text: String) -> Result<T, String> {
    decode_json(text.as_bytes(), "$")
}
pub async fn rv_from_value<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_path_to_error::deserialize(value).map_err(|e| typed_error("$", e))
}
pub async fn rv_encode_record<T: serde::Serialize>(value: T) -> Result<String, String> {
    serde_json::to_string(&value).map_err(|e| e.to_string())
}
pub async fn rv_encode_record_pretty<T: serde::Serialize>(value: T) -> Result<String, String> {
    serde_json::to_string_pretty(&value).map_err(|err| err.to_string())
}
pub async fn rv_encode_pretty<T: serde::Serialize>(value: T) -> Result<String, String> {
    let mut json = serde_json::to_value(value).map_err(|e| e.to_string())?;
    json.sort_all_objects();
    serde_json::to_string_pretty(&json).map_err(|e| e.to_string())
}
pub type Value = serde_json::Value;
pub async fn rv_value<T: serde::Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}
pub async fn rv_real(value: Value) -> Option<f64> {
    value.as_f64()
}
pub async fn rv_fixed(value: Value, places: u64) -> Result<String, String> {
    let n = value.as_f64().ok_or("expected a JSON number")?;
    if places > 20 {
        return Err("decimal precision exceeds 20".into());
    }
    Ok(format!("{n:.precision$}", precision = places as usize))
}
pub async fn rv_number_between(value: Value, minimum: Value, maximum: Value) -> bool {
    matches!((value.as_f64(), minimum.as_f64(), maximum.as_f64()),
        (Some(n), Some(min), Some(max)) if n >= min && n <= max)
}
pub async fn rv_raw_array(text: String) -> Result<super::RvList<String>, String> {
    let items: Vec<Box<serde_json::value::RawValue>> =
        serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(super::RvList::new(
        items.into_iter().map(|raw| raw.get().to_owned()).collect(),
    ))
}
pub async fn rv_raw_field(text: String, key: String) -> Result<String, String> {
    let mut fields: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>> =
        serde_json::from_str(&text).map_err(|e| e.to_string())?;
    fields
        .remove(&key)
        .map(|value| value.get().to_owned())
        .ok_or_else(|| format!("missing JSON field {key}"))
}
pub async fn rv_parse_bytes(bytes: super::Arc<[u8]>) -> Result<Value, String> {
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}
pub async fn rv_parse(text: String) -> Result<Value, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
}
pub async fn rv_encode(value: Value) -> String {
    value.to_string()
}
pub async fn rv_get(value: Value, key: String) -> Option<Value> {
    value.get(key).cloned()
}
pub async fn rv_pointer(value: Value, pointer: String) -> Option<Value> {
    value.pointer(&pointer).cloned()
}
pub async fn rv_keys(value: Value) -> Option<super::RvList<String>> {
    value
        .as_object()
        .map(|fields| super::RvList::new(fields.keys().cloned().collect()))
}
pub async fn rv_with_field(mut object: Value, key: String, value: Value) -> Result<Value, String> {
    object
        .as_object_mut()
        .ok_or("expected a JSON object")?
        .insert(key, value);
    Ok(object)
}
pub async fn rv_at(value: Value, index: u64) -> Option<Value> {
    value.get(usize::try_from(index).ok()?).cloned()
}
pub async fn rv_text(value: Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}
pub async fn rv_array(value: Value) -> Result<super::RvList<Value>, String> {
    match value {
        Value::Array(items) => Ok(super::RvList::new(items)),
        _ => Err("expected a JSON array".into()),
    }
}
pub async fn rv_bool(value: Value) -> Option<bool> {
    value.as_bool()
}
pub async fn rv_is_null(value: Value) -> bool {
    value.is_null()
}
pub async fn rv_is_i64(value: Value) -> bool {
    value.is_i64()
}
pub async fn rv_redact_keys(
    mut value: Value,
    fragments: super::RvList<String>,
    segments: super::RvList<String>,
) -> Value {
    fn redact(value: &mut Value, fragments: &[String], segments: &[String]) {
        match value {
            Value::Object(fields) => {
                fields.retain(|name, _| {
                    let name = name.to_ascii_lowercase();
                    !fragments.iter().any(|word| name.contains(word))
                        && !name
                            .split(|c: char| !c.is_ascii_alphanumeric())
                            .any(|part| segments.iter().any(|word| word == part))
                });
                for child in fields.values_mut() {
                    redact(child, fragments, segments);
                }
            }
            Value::Array(items) => {
                for item in items {
                    redact(item, fragments, segments);
                }
            }
            _ => {}
        }
    }
    redact(
        &mut value,
        &fragments.elements().collect::<Vec<_>>(),
        &segments.elements().collect::<Vec<_>>(),
    );
    value
}
pub async fn rv_int(value: Value) -> Option<u64> {
    value.as_u64()
}
