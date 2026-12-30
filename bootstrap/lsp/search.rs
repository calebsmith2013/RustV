// SPDX-License-Identifier: GPL-3.0-only
//! Search projects selected by the client. Never walk an entire directory tree.
#[cfg(rv_scanner)]
use super::super::scanner;
#[cfg(not(rv_scanner))]
use super::protocol::quote;
use super::{
    index::{Document, Key},
    protocol::{normalize, path},
    workspace, Buffers, Result, Value,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[cfg(rv_scanner)]
pub(super) fn roots(params: &Value) -> BTreeSet<PathBuf> {
    let mut roots = BTreeSet::new();
    scanner::rv_editor_search_roots(params.clone(), |uri| {
        let Ok(file) = path(&uri) else { return false };
        roots.insert(file);
        true
    });
    roots
}

#[cfg(not(rv_scanner))]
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
    #[cfg(rv_scanner)]
    let query = scanner::rv_editor_search_query(params.clone())?;
    #[cfg(not(rv_scanner))]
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
    let mut groups = vec![];
    for folder in folders {
        if let Ok(project) = workspace::Project::load(&folder) {
            files.extend(
                project
                    .tests()
                    .unwrap_or_default()
                    .into_iter()
                    .map(normalize),
            );
            let selected = project.files.into_iter().map(normalize).collect::<Vec<_>>();
            files.extend(selected.iter().cloned());
            groups.push((project.packages, selected));
        }
    }
    let docs = files
        .into_iter()
        .filter_map(|file| Document::read(&file, open).map(|doc| (file, doc)))
        .collect::<BTreeMap<_, _>>();
    let mut namespaces = BTreeMap::new();
    for (packages, selected) in groups {
        let scope = packages.modules(
            selected
                .iter()
                .filter_map(|file| Some((file.as_path(), docs.get(file)?.namespace.as_str()))),
        );
        for file in selected {
            if let Some(doc) = docs.get(&file) {
                let ns = scope.namespace(packages.owner(&file), &doc.namespace);
                if ns != doc.namespace {
                    namespaces.insert(file, ns);
                }
            }
        }
    }
    #[cfg(rv_scanner)]
    {
        let ordered = docs.iter().collect::<Vec<_>>();
        Ok(scanner::rv_editor_symbols(
            query,
            ordered.len() as u64,
            |i| {
                let (file, doc) = ordered[i as usize];
                let ns = namespaces.get(file).unwrap_or(&doc.namespace);
                (ns.clone(), doc.definitions.len() as u64)
            },
            |i, j| {
                let def = &ordered[i as usize].1.definitions[j as usize];
                let (module, parent) = match &def.key {
                    Key::v_Binding(..) | Key::v_Api(..) => return None,
                    Key::v_Module(..) => (true, String::new()),
                    Key::v_Item(..) => (false, String::new()),
                    Key::v_Method(_, ty, _) | Key::v_Field(_, ty, _) | Key::v_Variant(_, ty, _) => {
                        (false, ty.clone())
                    }
                };
                Some((def.name.clone(), def.kind as u64, module, parent))
            },
            |i, j| {
                let doc = ordered[i as usize].1;
                doc.location(doc.definitions[j as usize].index)
            },
        ))
    }
    #[cfg(not(rv_scanner))]
    ranked(query, docs, namespaces)
}

#[cfg(not(rv_scanner))]
fn ranked(
    query: String,
    docs: BTreeMap<PathBuf, Document>,
    namespaces: BTreeMap<PathBuf, String>,
) -> Result<String> {
    let mut hits = vec![];
    for (file, doc) in &docs {
        let ns = namespaces.get(file).unwrap_or(&doc.namespace);
        for def in &doc.definitions {
            let owner = match &def.key {
                Key::v_Binding(..) | Key::v_Api(..) => continue,
                Key::v_Module(..) => ns.rsplit_once('.').map_or("", |(key, _)| key).to_owned(),
                Key::v_Item(..) => ns.clone(),
                Key::v_Method(_, ty, _) | Key::v_Field(_, ty, _) | Key::v_Variant(_, ty, _) => {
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

#[cfg(not(rv_scanner))]
fn qualified(owner: &str, name: &str) -> String {
    if owner.is_empty() {
        name.into()
    } else {
        format!("{owner}.{name}")
    }
}
