// SPDX-License-Identifier: GPL-3.0-only
//! Keep JSON numbers out of JavaScript's Number parser. Also keep object
//! entries in order so a duplicate record field cannot silently overwrite
//! the first occurrence. Serde still checks UTF-8, nesting and number syntax.
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{json, Value};
use std::fmt;

pub(super) struct Input(pub Value);

impl<'de> Deserialize<'de> for Input {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(JsonVisitor)
    }
}

struct JsonVisitor;

impl<'de> Visitor<'de> for JsonVisitor {
    type Value = Input;

    fn expecting(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Input, E> {
        Ok(Input(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Input, E> {
        Ok(Input(Value::Bool(value)))
    }

    fn visit_str<E>(self, value: &str) -> Result<Input, E> {
        Ok(Input(Value::String(value.to_owned())))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Input, E> {
        Ok(Input(json!({"integer": value.to_string()})))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Input, E> {
        Ok(Input(json!({"integer": value.to_string()})))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Input, E> {
        Ok(Input(json!({"real": value})))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Input, A::Error> {
        let mut items = Vec::new();
        while let Some(Input(value)) = seq.next_element()? {
            items.push(value);
        }
        Ok(Input(Value::Array(items)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Input, A::Error> {
        let mut fields = Vec::new();
        while let Some((name, Input(value))) = map.next_entry::<String, Input>()? {
            fields.push(Value::Array(vec![Value::String(name), value]));
        }
        let object = serde_json::Map::from_iter([("fields".to_owned(), Value::Array(fields))]);
        Ok(Input(Value::Object(object)))
    }
}
