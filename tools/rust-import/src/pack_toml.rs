// SPDX-License-Identifier: GPL-3.0-only
//! TOML reader for the installed pack helper on Python 3.9 and 3.10.
use std::io::{self, Read, Write};
use toml::{Table, Value};

// Share the bootstrap encoder without adding a crate to the importer.
#[allow(dead_code)]
mod codec {
    include!("../../../bootstrap/json.rs");
    pub(super) use json::quote;
}

fn encode(value: &Value, out: &mut String) -> Result<(), String> {
    match value {
        Value::String(s) => out.push_str(&codec::quote(s)),
        Value::Integer(n) => out.push_str(&n.to_string()),
        Value::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Float(n) if n.is_finite() => out.push_str(&format!("{n:?}")),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode(item, out)?;
            }
            out.push(']');
        }
        Value::Table(fields) => {
            out.push('{');
            for (i, (key, item)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&codec::quote(key));
                out.push(':');
                encode(item, out)?;
            }
            out.push('}');
        }
        // The pack helper cannot round-trip these through its JSON scalars.
        Value::Float(_) | Value::Datetime(_) => {
            return Err("native packs require finite numbers and quoted dates".into());
        }
    }
    Ok(())
}

fn convert(input: &str) -> Result<String, String> {
    let doc = input
        .parse::<Table>()
        .map_err(|_| "invalid native pack TOML document")?;
    let mut out = String::new();
    encode(&Value::Table(doc), &mut out)?;
    Ok(out)
}

pub fn run() -> Result<(), String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let json = convert(&input)?;
    io::stdout()
        .lock()
        .write_all(json.as_bytes())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_types_and_escapes_keys_and_strings() {
        let doc = r#"[[package]]
"hé\"llo" = [true, false, -1, 2.0, "a\tb\\c\n\u0000"]
"#;
        assert_eq!(
            convert(doc).unwrap(),
            r#"{"package":[{"hé\"llo":[true,false,-1,2.0,"a\tb\\c\n\u0000"]}]}"#
        );
    }

    #[test]
    fn rejects_invalid_or_unrepresentable_values() {
        for doc in [
            "a = ",
            "a = 1\na = 2",
            "a = 2000-01-01",
            "a = nan",
            "a = +inf",
        ] {
            assert!(convert(doc).is_err());
        }
    }
}
