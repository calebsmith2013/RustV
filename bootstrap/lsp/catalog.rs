// SPDX-License-Identifier: GPL-3.0-only
//! The packaged, offline manual is the API index for this SDK.
use super::{driver_path, json, sdk, Result, Value};
use std::collections::BTreeMap;

pub(super) struct Entry {
    pub signature: String,
    pub summary: String,
    pub params: Vec<String>,
    pub browser: bool,
}
pub(super) type Catalog = BTreeMap<String, Entry>;

pub(super) fn load() -> Result<Catalog> {
    let path = sdk::site(&driver_path()?).join("compiled/manual.js");
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let data = text
        .split_once(" = ")
        .ok_or("invalid manual")?
        .1
        .trim()
        .trim_end_matches(';');
    let manual = json::parse(data.as_bytes())?;
    let mut api = Catalog::new();
    for entry in manual.field("api")?.list()? {
        let key = entry.field("name")?.text()?;
        let args = entry.field("args")?.list()?;
        let types = entry.field("types")?.list()?;
        let mut params = vec![];
        for (name, kind) in args.iter().zip(types) {
            params.push(format!("{} {}", kind.text()?, name.text()?));
        }
        let result = entry.field("returns")?.text()?;
        let signature = format!("{key}({}) -> {result}", params.join(", "));
        let summary = entry.field("summary")?.text()?.to_owned();
        let browser = matches!(entry.field("browser"), Ok(Value::Bool(true)));
        api.insert(
            key.to_owned(),
            Entry {
                signature,
                summary,
                params,
                browser,
            },
        );
    }
    Ok(api)
}

pub(super) fn fallback() -> Catalog {
    let mut api = Catalog::new();
    for (name, params, result) in [
        ("print", "text value", "unit"),
        ("int_text", "int value", "text"),
        ("list_len", "list<T> values", "int"),
        ("some", "T value", "option<T>"),
        ("ok", "T value", "result<T>"),
        ("err", "text message", "result<T>"),
    ] {
        let entry = Entry {
            signature: format!("{name}({params}) -> {result}"),
            params: vec![params.into()],
            summary: "Install the matching offline manual for the full API.".into(),
            browser: true,
        };
        api.insert(name.to_owned(), entry);
    }
    api
}
