// SPDX-License-Identifier: GPL-3.0-only
//! Signatures and fields travel with the native compiler. A matching
//! manual can add descriptions without changing the types being checked.
use super::{sdk, Result, Value};
use super::super::capabilities::Target;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Entry {
    pub signature: String,
    summary: String,
    checked_summary: std::cell::OnceCell<Option<String>>,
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
    target: Option<Target>,
    unavailable: BTreeMap<String, String>,
}

impl Catalog {
    pub fn modules(&self) -> BTreeSet<&str> {
        self.entries.keys().chain(self.types.keys()).chain(self.fields.keys())
            .filter_map(|key| key.split_once('.').map(|(group, _)| group))
            .chain(super::STANDARD_MODULES.iter().map(|&(group, _)| group)).collect()
    }

    // One snapshot per server, shared by SDK lookup and language features.
    // A missing module covers every member. Supported modules can still
    // have individual operations that need an optional provider.
    pub fn restrictions(&self, target: Target, include_calls: bool) -> BTreeMap<String, String> {
        let mut notes = BTreeMap::new();
        for group in self.modules() {
            let kind = if super::super::semantic_types::sdk_package(group) { "sdk" }
                else if matches!(group, "lantern" | "engine" | "native") { "module" }
                else { "std" };
            if let Some(note) = target.check(kind, group) { notes.insert(group.to_owned(), note); }
        }
        let mut check = |name: &String| {
            if warning(&notes, name).is_none() {
                if let Some(note) = target.check("call", name) { notes.insert(name.clone(), note); }
            }
        };
        self.types.keys().chain(self.fields.keys()).for_each(&mut check);
        if include_calls { self.entries.keys().for_each(check); }
        notes
    }

    // An interactive session rarely needs all four thousand operations.
    // Check a call once when the editor requests its documentation.
    pub fn summary<'a>(&self, key: &str, item: &'a Entry) -> &'a String {
        let Some(target) = self.target else { return &item.summary; };
        item.checked_summary.get_or_init(|| {
            let mut note = warning(&self.unavailable, key).cloned().or_else(|| target.check("call", key))?;
            if !item.summary.is_empty() {
                note.push_str("\n\n");
                note.push_str(&item.summary);
            }
            Some(note)
        }).as_ref().unwrap_or(&item.summary)
    }

    pub fn warning(&self, name: &str) -> &str {
        warning(&self.unavailable, name).map_or("", String::as_str)
    }

    pub fn type_detail(&self, name: &str) -> Option<String> {
        if let Some(values) = self.enums.get(name) {
            return Some(format!("enum {name} {{ {} }}", values.join(", ")));
        }
        self.types.get(name).cloned()
    }
}

fn warning<'a>(notes: &'a BTreeMap<String, String>, name: &str) -> Option<&'a String> {
    notes.get(name).or_else(|| notes.get(name.split_once('.')?.0))
}

#[cfg(rv_scanner)]
pub(super) fn builtins() -> Catalog {
    use super::super::scanner::{rv_editor_catalog_row, rv_EditorCatalogRow as Row};
    let signatures: BTreeMap<_, _> = super::super::semantic_types::editor_signatures().collect();
    let mut api = Catalog {
        types: super::super::semantic_types::editor_types().collect(),
        ..Catalog::default()
    };
    for line in include_str!("catalog.api")
        .lines()
        .chain(include_str!("../records.api").lines())
        .filter(|s| !s.starts_with('#'))
    {
        let item = rv_editor_catalog_row(line.to_owned(),
            |name| signatures.get(&name).map(|s| (*s).to_owned()))
            .expect("invalid generated editor catalog");
        match item {
            Row::v_Call(name, signature, params, output, needs_await) => {
                api.entries.insert(name, Entry {
                    signature, params: params.into_vec(), output, needs_await,
                    summary: String::new(), checked_summary: Default::default(), browser: None,
                });
            }
            Row::v_Trait(name, label, start, dot) => {
                api.traits.push((&line[start as usize..dot as usize], &line[dot as usize + 1..]));
                api.types.insert(name, label);
            }
            Row::v_Enum(name, spans) => {
                api.enums.insert(name, spans.into_vec().into_iter()
                    .map(|(i, j)| &line[i as usize..j as usize]).collect());
            }
            Row::v_Record(name, fields) => {
                api.fields.insert(name, fields.into_vec().into_iter().collect());
            }
        }
    }
    api
}

#[cfg(not(rv_scanner))]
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
                checked_summary: Default::default(),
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

pub(super) fn load(target: Option<Target>) -> Catalog {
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
    if let Some(target) = target {
        api.target = Some(target);
        api.unavailable = api.restrictions(target, false);
    }
    api
}
