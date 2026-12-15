// SPDX-License-Identifier: GPL-3.0-only
//! Search projects selected by the client. Never walk an entire directory tree.
use super::{
    index::{Document, Key},
    protocol::{normalize, path, quote},
    workspace, Buffers, Result, Value,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn roots(params: &Value) -> BTreeSet<PathBuf> {
    let mut roots = BTreeSet::new();
    if let Ok(folders) = params.field("workspaceFolders").and_then(Value::list) {
        for folder in folders {
            if let Ok(file) = folder.field("uri").and_then(Value::text).and_then(path) {
                roots.insert(file);
            }
        }
    }
    if roots.is_empty() {
        if let Ok(file) = params.field("rootUri").and_then(Value::text).and_then(path) {
            roots.insert(file);
        }
    }
    roots
}

pub(super) fn symbols(params: &Value, roots: &BTreeSet<PathBuf>, open: &Buffers) -> Result<String> {
    let query = params
        .field("query")?
        .text()?
        .trim()
        .to_ascii_lowercase()
        .replace("::", ".");
    let mut files = open.keys().cloned().collect::<BTreeSet<_>>();
    let mut folders = roots.clone();
    for file in open.keys() {
        if let Some(dir) = file.parent().and_then(workspace::root) {
            folders.insert(dir.to_owned());
        }
    }
    for folder in folders {
        if let Ok(project) = workspace::Project::load(&folder) {
            files.extend(
                project
                    .tests()
                    .unwrap_or_default()
                    .into_iter()
                    .map(normalize),
            );
            files.extend(project.files.into_iter().map(normalize));
        }
    }
    let mut hits = vec![];
    for file in files {
        let Some(doc) = Document::read(&file, open) else {
            continue;
        };
        for def in &doc.definitions {
            let owner = match &def.key {
                Key::Binding(..) | Key::Api(..) => continue,
                Key::Module(..) => String::new(),
                Key::Item(ns, _) => ns.clone(),
                Key::Method(ns, ty, _) | Key::Field(ns, ty, _) | Key::Variant(ns, ty, _) => {
                    qualified(ns, ty)
                }
            };
            let name = qualified(&owner, &def.name).to_ascii_lowercase();
            if !name.contains(&query) {
                continue;
            }
            let row = format!(
                r#"{{"name":{},"kind":{},"containerName":{},"location":{}}}"#,
                quote(&def.name),
                def.kind,
                quote(&owner),
                doc.location(def.index)
            );
            hits.push((
                !def.name.to_ascii_lowercase().starts_with(&query),
                name,
                row,
            ));
        }
    }
    hits.sort_unstable();
    Ok(format!(
        "[{}]",
        hits.into_iter()
            .map(|(_, _, row)| row)
            .collect::<Vec<_>>()
            .join(",")
    ))
}

fn qualified(owner: &str, name: &str) -> String {
    if owner.is_empty() {
        name.into()
    } else {
        format!("{owner}.{name}")
    }
}
