// SPDX-License-Identifier: GPL-3.0-only
//! Signatures and fields travel with the native compiler. A matching
//! manual can add descriptions without changing the types being checked.
use super::{sdk, Result, Value};
use std::collections::BTreeMap;

pub(super) struct Entry {
    pub signature: String,
    pub summary: String,
    pub params: Vec<String>,
    pub output: String,
    pub needs_await: bool,
    pub browser: Option<bool>,
}

#[derive(Default)]
pub(super) struct Catalog {
    pub entries: BTreeMap<String, Entry>,
    pub types: BTreeMap<String, String>,
    pub traits: Vec<(&'static str, &'static str)>,
    pub enums: BTreeMap<String, Vec<&'static str>>,
    pub fields: BTreeMap<String, BTreeMap<String, String>>,
}

impl Catalog {
    pub fn type_detail(&self, name: &str) -> Option<String> {
        if let Some(values) = self.enums.get(name) {
            return Some(format!("enum {name} {{ {} }}", values.join(", ")));
        }
        self.types.get(name).cloned()
    }
}

pub(super) fn builtins() -> Catalog {
    let types: BTreeMap<_, _> = super::super::semantic_types::editor_signatures().collect();
    let mut api = Catalog {
        types: super::super::semantic_types::editor_types().collect(),
        ..Catalog::default()
    };
    for line in include_str!("catalog.api")
        .lines()
        .chain(include_str!("../records.api").lines())
        .filter(|s| !s.starts_with('#'))
    {
        let mut row = line.split('\t');
        let tag = row.next().unwrap();
        let name = row.next().unwrap();
        let (output, params) = match tag {
            "args" => {
                let mut types = types[name].split('\t');
                let result = types.next().unwrap();
                let params = types
                    .zip(row)
                    .map(|(kind, arg)| format!("{kind} {arg}"))
                    .collect::<Vec<_>>();
                (result, params)
            }
            "call" => (row.next().unwrap(), row.map(str::to_owned).collect()),
            "trait" => {
                api.traits.push(name.split_once('.').unwrap());
                api.types.insert(name.to_owned(), format!("trait {name}"));
                continue;
            }
            "enum" => {
                api.enums.insert(name.to_owned(), row.collect());
                continue;
            }
            "record" => {
                let fields = row
                    .map(|pair| {
                        let (ty, field) = pair.rsplit_once(' ').unwrap();
                        (field.to_owned(), ty.to_owned())
                    })
                    .collect();
                api.fields.insert(name.to_owned(), fields);
                continue;
            }
            _ => unreachable!("invalid generated editor catalog"),
        };
        // The reference describes the value returned by await_rust.
        let awaited = output.strip_prefix("Future<").and_then(|s| s.strip_suffix('>'));
        let output = awaited.unwrap_or(output);
        let mut call = format!("{name}({})", params.join(", "));
        if awaited.is_some() {
            call = format!("await_rust({call})");
        }
        api.entries.insert(
            name.to_owned(),
            Entry {
                signature: format!("{call} -> {output}"),
                needs_await: awaited.is_some(),
                params,
                output: output.to_owned(),
                summary: String::new(),
                browser: None,
            },
        );
    }
    api
}

fn describe(api: &mut Catalog, data: &Value) -> Result<()> {
    let name = data.field("name")?.text()?;
    let Some(item) = api.entries.get_mut(name) else {
        return Ok(());
    };
    let args = data.field("args")?.list()?;
    let types = data.field("types")?.list()?;
    if item.output != data.field("returns")?.text()?
        || args.len() != item.params.len()
        || types.len() != args.len()
    {
        return Ok(());
    }
    for ((kind, name), param) in types.iter().zip(args).zip(&item.params) {
        if param.rsplit_once(' ') != Some((kind.text()?, name.text()?)) {
            return Ok(());
        }
    }
    item.summary = data.field("summary")?.text()?.to_owned();
    if let Some(super::json::Bool(supported)) = data.optional("browser")? {
        item.browser = Some(*supported);
    }
    Ok(())
}

pub(super) fn load() -> Catalog {
    let mut api = builtins();
    if let Ok(manual) = sdk::manual() {
        let version = manual.field("version").and_then(Value::text);
        if version == Ok(include_str!("../../VERSION").trim()) {
            if let Ok(entries) = manual.field("api").and_then(Value::list) {
                for entry in entries {
                    // Malformed or outdated documentation affects only this call.
                    let _ = describe(&mut api, entry);
                }
            }
        }
    }
    api
}
