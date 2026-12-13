// SPDX-License-Identifier: GPL-3.0-only
use serde::{de::DeserializeOwned, Serialize};

#[path = "toml_document.rs"]
mod document;
pub use document::{
    rv_document, rv_fragment, rv_get_json, rv_get_text, rv_index, rv_key, rv_query, rv_remove,
    rv_render, rv_set_json, rv_set_text, Document, Query,
};

pub async fn rv_parse(source: String) -> Result<serde_json::Value, String> {
    ::toml::from_str(&source).map_err(|e| e.to_string())
}

pub async fn rv_decode<T: DeserializeOwned>(source: String) -> Result<T, String> {
    ::toml::from_str(&source).map_err(|e| e.to_string())
}

pub async fn rv_encode<T: Serialize>(value: T) -> Result<String, String> {
    ::toml::to_string(&value).map_err(|e| e.to_string())
}

pub async fn rv_encode_pretty<T: Serialize>(value: T) -> Result<String, String> {
    ::toml::to_string_pretty(&value).map_err(|e| e.to_string())
}

/// Address only real named tables. Inline tables are values in a TOML
/// document and should not be silently expanded during a surgical edit.
pub async fn rv_is_table_at(raw: String, path: rustv_std::RvList<String>) -> Result<bool, String> {
    let document = raw
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| e.to_string())?;
    let mut table = document.as_table();
    for key in path.elements() {
        let Some(next) = table.get(&key).and_then(toml_edit::Item::as_table) else {
            return Ok(false);
        };
        table = next;
    }
    Ok(true)
}
fn inline(value: &serde_json::Value) -> Result<toml_edit::Value, String> {
    use serde_json::Value;
    Ok(match value {
        Value::Null => return Err("TOML cannot encode null values".into()),
        Value::String(s) => toml_edit::Value::from(s.as_str()),
        Value::Bool(b) => toml_edit::Value::from(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.into()
            } else if n.is_u64() {
                return Err("integer exceeds the TOML signed range".into());
            } else {
                n.as_f64().ok_or("invalid TOML float")?.into()
            }
        }
        Value::Array(items) => {
            let mut a = toml_edit::Array::new();
            for item in items {
                a.push(inline(item)?);
            }
            a.into()
        }
        Value::Object(items) => {
            let mut t = toml_edit::InlineTable::new();
            for (key, item) in items {
                t.insert(key, inline(item)?);
            }
            t.into()
        }
    })
}

/// Replace or patch a named TOML table while retaining the rest of the source
/// document and its comments. Null fields request deletion in patch mode.
pub async fn rv_edit_table(
    raw: String,
    parent: rustv_std::RvList<String>,
    key: String,
    keys: rustv_std::RvList<String>,
    values: rustv_std::RvList<serde_json::Value>,
    replace: bool,
) -> Result<String, String> {
    if keys.len() != values.len() {
        return Err("field names and values differ in length".into());
    }
    let mut document = raw
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| e.to_string())?;
    let mut table = document.as_table_mut();
    for component in parent.elements() {
        if !table.contains_key(&component) {
            table.insert(&component, toml_edit::Item::Table(toml_edit::Table::new()));
        }
        table = table
            .get_mut(&component)
            .and_then(toml_edit::Item::as_table_mut)
            .ok_or("parent is not a TOML table")?;
    }
    if replace || !table.contains_key(&key) {
        table.insert(&key, toml_edit::Item::Table(toml_edit::Table::new()));
    }
    let dest = table
        .get_mut(&key)
        .and_then(toml_edit::Item::as_table_mut)
        .ok_or("expected a TOML table")?;
    for (name, value) in keys.elements().zip(values.elements()) {
        if value.is_null() {
            dest.remove(&name);
        } else {
            dest.insert(&name, toml_edit::Item::Value(inline(&value)?));
        }
    }
    Ok(document.to_string())
}

/// Reapply one child from a snapshot while keeping unrelated later edits.
/// If the parent was originally absent, remove the empty parent when possible.
pub async fn rv_restore_entry(
    raw: String,
    snapshot: String,
    parent: String,
    key: String,
) -> Result<String, String> {
    use toml_edit::{DocumentMut, Item, Table};
    let before = snapshot.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    let before_parent = before.get(&parent).and_then(Item::as_table);
    let mut current = raw.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    if let Some(previous) = before_parent.and_then(|t| t.get(&key)) {
        if !current.as_table().contains_key(&parent) {
            current[&parent] = Item::Table(Table::new());
        }
        current[&parent]
            .as_table_mut()
            .ok_or("destination parent is not a TOML table")?
            .insert(&key, previous.clone());
    } else if let Some(table) = current.get_mut(&parent).and_then(Item::as_table_mut) {
        table.remove(&key);
        if before_parent.is_none() && table.is_empty() {
            current.as_table_mut().remove(&parent);
        }
    }
    Ok(current.to_string())
}
