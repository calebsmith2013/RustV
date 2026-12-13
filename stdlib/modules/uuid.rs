// SPDX-License-Identifier: GPL-3.0-only
//! UUIDs keep the full 128 bits until the caller chooses a representation.
pub use ::uuid::Uuid as Value;
use std::sync::Arc;

pub async fn rv_parse(text: String) -> Result<Value, String> {
    Value::parse_str(&text).map_err(|e| e.to_string())
}

pub async fn rv_namespace(name: String) -> Result<Value, String> {
    match name.to_ascii_lowercase().as_str() {
        "dns" => Ok(Value::NAMESPACE_DNS),
        "url" => Ok(Value::NAMESPACE_URL),
        "oid" => Ok(Value::NAMESPACE_OID),
        "x500" => Ok(Value::NAMESPACE_X500),
        _ => rv_parse(name).await,
    }
}

pub async fn rv_nil() -> Value {
    Value::nil()
}

pub async fn rv_max() -> Value {
    Value::max()
}

pub async fn rv_bytes(value: Value) -> Arc<[u8]> {
    Arc::from(value.as_bytes().as_slice())
}

pub async fn rv_from_bytes(bytes: Arc<[u8]>) -> Result<Value, String> {
    Value::from_slice(&bytes).map_err(|e| e.to_string())
}

pub async fn rv_hyphenated(value: Value) -> String {
    value.to_string()
}

pub async fn rv_simple(value: Value) -> String {
    value.simple().to_string()
}

pub async fn rv_braced(value: Value) -> String {
    value.braced().to_string()
}

pub async fn rv_urn(value: Value) -> String {
    value.urn().to_string()
}

pub async fn rv_version(value: Value) -> u64 {
    value.get_version_num() as u64
}

pub async fn rv_version_name(value: Value) -> Option<String> {
    value.get_version().map(|v| format!("{v:?}"))
}

pub async fn rv_variant(value: Value) -> String {
    format!("{:?}", value.get_variant())
}

pub async fn rv_node(value: Value) -> Option<Arc<[u8]>> {
    value.get_node_id().map(|node| Arc::from(node.as_slice()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timestamp {
    pub p_seconds: u64,
    pub p_nanos: u64,
}

pub async fn rv_timestamp(value: Value) -> Option<Timestamp> {
    let time = value.get_timestamp()?;
    // Gregorian UUID timestamps can predate the Unix epoch. RustV's unsigned
    // time convention must not turn them into dates thousands of years ahead.
    if matches!(value.get_version_num(), 1 | 6)
        && time.to_gregorian().0 < ::uuid::timestamp::UUID_TICKS_BETWEEN_EPOCHS
    {
        return None;
    }
    let (p_seconds, nanos) = time.to_unix();
    Some(Timestamp {
        p_seconds,
        p_nanos: nanos.into(),
    })
}

pub async fn rv_unix_ms(value: Value) -> Option<u64> {
    let time = rv_timestamp(value).await?;
    time.p_seconds
        .checked_mul(1000)?
        .checked_add(time.p_nanos / 1_000_000)
}

pub async fn rv_v3(namespace: Value, name: Arc<[u8]>) -> Value {
    Value::new_v3(&namespace, &name)
}

pub async fn rv_v5(namespace: Value, name: Arc<[u8]>) -> Value {
    Value::new_v5(&namespace, &name)
}

// The browser target has neither a clock nor an entropy source.
#[cfg(not(target_family = "wasm"))]
fn random_node() -> [u8; 6] {
    let mut node = [0u8; 6];
    node.copy_from_slice(&Value::new_v4().as_bytes()[..6]);
    node[0] |= 1;
    node
}

#[cfg(not(target_family = "wasm"))]
fn process_node() -> &'static [u8; 6] {
    static NODE: std::sync::OnceLock<[u8; 6]> = std::sync::OnceLock::new();
    NODE.get_or_init(random_node)
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_random_node() -> Arc<[u8]> {
    Arc::from(random_node().as_slice())
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_v1() -> Value {
    Value::now_v1(process_node())
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_v1_with_node(node: Arc<[u8]>) -> Result<Value, String> {
    Ok(Value::now_v1(
        node.as_ref()
            .try_into()
            .map_err(|_| "expected a six-byte node")?,
    ))
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_v4() -> Value {
    Value::new_v4()
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_v6() -> Value {
    Value::now_v6(process_node())
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_v6_with_node(node: Arc<[u8]>) -> Result<Value, String> {
    Ok(Value::now_v6(
        node.as_ref()
            .try_into()
            .map_err(|_| "expected a six-byte node")?,
    ))
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_v7() -> Value {
    Value::now_v7()
}
