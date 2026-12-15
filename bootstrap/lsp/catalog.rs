// SPDX-License-Identifier: GPL-3.0-only
//! The packaged, offline manual is the API index for this SDK.
use super::{sdk, Result, Value};
use std::collections::BTreeMap;

pub(super) struct Entry {
    pub signature: String,
    pub summary: String,
    pub params: Vec<String>,
    pub output: String,
    pub browser: bool,
}
#[derive(Default)]
pub(super) struct Catalog {
    pub entries: BTreeMap<String, Entry>,
    pub fields: BTreeMap<String, BTreeMap<String, String>>,
}

pub(super) fn load() -> Result<Catalog> {
    let manual = sdk::manual()?;
    let mut api = Catalog::default();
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
        api.entries.insert(
            key.to_owned(),
            Entry {
                signature,
                summary,
                params,
                output: result.to_owned(),
                browser,
            },
        );
    }
    if let Some(Value::Object(types)) = manual.optional("apiFields")? {
        for (ty, row) in types {
            if let Value::Object(fields) = row {
                let mut members = BTreeMap::new();
                for (name, typ) in fields {
                    members.insert(name.clone(), typ.text()?.to_owned());
                }
                api.fields.insert(ty.clone(), members);
            }
        }
    }
    Ok(api)
}

pub(super) fn fallback() -> Catalog {
    let mut api = Catalog::default();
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
            output: result.into(),
            summary: "Install the matching offline manual for the full API.".into(),
            browser: true,
        };
        api.entries.insert(name.to_owned(), entry);
    }
    api
}
