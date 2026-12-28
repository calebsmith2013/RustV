// SPDX-License-Identifier: GPL-3.0-only
//! Borrow the wire buffer while RustV reads one document. The SDK's
//! existing Rust consumers can inspect the owned result by reference.
use super::scanner::{rv_driver_json, rv_driver_quote};
pub use super::scanner::rv_DriverValue as Value;
#[allow(unused_imports)]
pub use self::Value::{v_Bool as Bool, v_Null as Null, v_Number as Number, v_Text as Text};

fn byte(data: &[u8], i: u64) -> u64 {
    data.get(i as usize).map_or(256, |&b| u64::from(b))
}

pub fn parse(data: &[u8]) -> Result<Value, String> {
    let source = std::str::from_utf8(data).map_err(|_| "invalid JSON UTF-8")?;
    rv_driver_json(|i| byte(data, i), |i, j| source[i as usize..j as usize].to_owned())
}

pub fn quote(s: &str) -> String {
    rv_driver_quote(|i| byte(s.as_bytes(), i), |i, j| s[i as usize..j as usize].to_owned())
}

impl Value {
    pub fn field(&self, key: &str) -> Result<&Value, String> {
        self.optional(key)?.ok_or_else(|| format!("missing {key}"))
    }

    pub fn optional(&self, key: &str) -> Result<Option<&Value>, String> {
        match self {
            Value::v_Object(obj) => Ok(obj.as_map().get(key)),
            _ => Err("expected JSON object".into()),
        }
    }

    pub fn list(&self) -> Result<&[Value], String> {
        match self {
            Value::v_Array(items) => Ok(items.as_slice()),
            _ => Err("expected JSON array".into()),
        }
    }

    pub fn text(&self) -> Result<&str, String> {
        match self {
            Text(value) => Ok(value),
            _ => Err("expected JSON string".into()),
        }
    }

    pub fn uint(&self) -> Result<usize, String> {
        match self {
            Number(n) => n.parse().map_err(|_| "expected unsigned integer".into()),
            _ => Err("expected JSON number".into()),
        }
    }
}
