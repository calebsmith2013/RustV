// SPDX-License-Identifier: GPL-3.0-only
//! Propose edits only when they keep existing references bound to the same
//! declarations and the complete edited project passes the SDK checker.
#[cfg(rv_scanner)]
use super::super::scanner;
#[cfg(not(rv_scanner))]
use super::protocol::quote;
use super::{
    check,
    features::reference_key,
    index::{Definition, Document, Index, Key},
    Result,
};
use std::collections::BTreeSet;

#[cfg(rv_scanner)]
fn allowed_name(name: &str) -> bool {
    scanner::rv_editor_rename_name(name.to_owned())
}

#[cfg(not(rv_scanner))]
fn allowed_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !super::super::parser::Parser::reserved_name(name)
        && !matches!(
            name,
            "self" | "Self" | "impl" | "trait" | "loop" | "pub" | "module" | "type" | "try"
        )
}

// A trait, its implementations and named calls on bounded parameters
// share method and parameter names. Keep ordinary methods separate.
#[cfg(rv_scanner)]
fn contract(index: &Index, doc: &Document, method: &Definition) -> Option<Key> {
    scanner::rv_editor_method_contract(
        method.key.clone(), method.name.clone(), doc.contracts.get(&method.index).map(|&i| i as u64),
        |i| index.resolve(doc, i as usize),
    )
}

#[cfg(not(rv_scanner))]
fn contract(index: &Index, doc: &Document, method: &Definition) -> Option<Key> {
    let Some(pos) = doc.contracts.get(&method.index) else {
        return Some(method.key.clone());
    };
    let Key::v_Item(ns, ty) = index.resolve(doc, *pos)? else {
        return None;
    };
    Some(Key::v_Method(ns, ty, method.name.clone()))
}

#[cfg(rv_scanner)]
fn position(doc: &Document, i: u64) -> (u64, u64, u64) {
    let d = &doc.definitions[i as usize];
    (d.kind as u64, d.index as u64, d.limit as u64)
}

fn family(index: &Index, key: &Key) -> Option<BTreeSet<Key>> {
    let (doc, def) = index.find(key)?;
    #[cfg(rv_scanner)]
    if !scanner::rv_editor_rename_allowed(key.clone(), allowed_name(&def.name)) {
        return None;
    }
    #[cfg(not(rv_scanner))]
    if !allowed_name(&def.name)
        || matches!(key, Key::v_Module(..) | Key::v_Api(..))
        || matches!(key, Key::v_Item(ns, name) if ns.is_empty() && name == "main")
    {
        return None;
    }
    let mut keys = BTreeSet::from([key.clone()]);
    let parameter = def.kind == 13;
    let method = match key {
        Key::v_Method(..) => Some(def),
        #[cfg(rv_scanner)]
        Key::v_Binding(..) => scanner::rv_editor_rename_scope(
            doc.definitions.len() as u64,
            6,
            def.index as u64,
            0,
            true,
            |i| position(doc, i),
            |_| false,
        )
        .map(|i| &doc.definitions[i as usize]),
        #[cfg(not(rv_scanner))]
        Key::v_Binding(..) => doc
            .definitions
            .iter()
            .find(|d| d.kind == 6 && d.index < def.index && def.index < d.limit),
        _ => None,
    };
    if let Some(method) = method {
        let group = contract(index, doc, method)?;
        index.find(&group)?;
        for file in index.files.values() {
            #[cfg(rv_scanner)]
            {
                let members = scanner::rv_editor_rename_members(
                    file.definitions.len() as u64,
                    parameter,
                    |i| position(file, i),
                    |i| file.definitions[i as usize].name == method.name,
                    |i| Some(contract(index, file, &file.definitions[i as usize])? == group),
                    |i| file.definitions[i as usize].name == def.name,
                )?;
                for &i in members.as_slice() {
                    keys.insert(file.definitions[i as usize].key.clone());
                }
            }
            #[cfg(not(rv_scanner))]
            for other in file
                .definitions
                .iter()
                .filter(|d| d.kind == 6 && d.name == method.name)
            {
                if contract(index, file, other)? != group {
                    continue;
                }
                let member = if parameter {
                    file.definitions.iter().find(|p| {
                        p.kind == 13
                            && p.name == def.name
                            && other.index < p.index
                            && p.index < other.limit
                    })?
                } else {
                    other
                };
                keys.insert(member.key.clone());
            }
        }
    }
    let mut found = BTreeSet::new();
    for (path, file) in &index.files {
        for member in file.definitions.iter().filter(|d| keys.contains(&d.key)) {
            if !index.owned.contains(path) || !found.insert(&member.key) {
                return None;
            }
        }
    }
    (found.len() == keys.len()).then_some(keys)
}

#[cfg(rv_scanner)]
fn alias(index: &Index, doc: &Document, i: usize, key: &Key) -> bool {
    scanner::rv_editor_alias_target(key.clone(), || doc.explicit_alias(i),
        || index.owned.iter().any(|p| index.files[p].uri == doc.uri))
}

#[cfg(not(rv_scanner))]
fn alias(index: &Index, doc: &Document, i: usize, key: &Key) -> bool {
    matches!(key, Key::v_Module(_))
        && doc.explicit_alias(i)
        && index.owned.iter().any(|p| index.files[p].uri == doc.uri)
}

#[cfg(rv_scanner)]
pub(super) fn prepare(index: &Index, doc: &Document, i: usize, key: &Key) -> String {
    scanner::rv_editor_prepare_rename(
        alias(index, doc, i, key) || family(index, key).is_some(),
        doc.word(i).to_owned(),
        || doc.range(i),
    )
}

#[cfg(not(rv_scanner))]
pub(super) fn prepare(index: &Index, doc: &Document, i: usize, key: &Key) -> String {
    if alias(index, doc, i, key) || family(index, key).is_some() {
        format!(
            r#"{{"range":{},"placeholder":{}}}"#,
            doc.range(i),
            quote(doc.word(i))
        )
    } else {
        "null".into()
    }
}

fn binding<'a>(index: &'a Index, doc: &Document, i: usize) -> Option<(&'a str, usize)> {
    let (source, member) = index.find(&reference_key(index, doc, i)?)?;
    Some((&source.uri, member.index))
}

#[cfg(rv_scanner)]
fn verify(index: &Index, after: &Index, old: &str, new: &str) -> Result<()> {
    for (path, doc) in &index.files {
        let updated = &after.files[path];
        scanner::rv_editor_rename_bindings(
            doc.names.len() as u64,
            updated.names.len() as u64,
            old.to_owned(),
            new.to_owned(),
            |i| {
                let name = &doc.names[i as usize];
                name == new || name == old
            },
            |i| binding(index, doc, i as usize) == binding(after, updated, i as usize),
        )?;
    }
    let output = check::compiler(after)?;
    scanner::rv_editor_rename_verify(output.status.success(), || {
        String::from_utf8_lossy(&output.stderr).into_owned()
    })
}

#[cfg(not(rv_scanner))]
fn verify(index: &Index, after: &Index, old: &str, new: &str) -> Result<()> {
    for (path, doc) in &index.files {
        let updated = &after.files[path];
        if doc.names.len() != updated.names.len() {
            return Err("the new name changes token boundaries".into());
        }
        for (i, name) in doc.names.iter().enumerate() {
            if (name == new || name == old) && binding(index, doc, i) != binding(after, updated, i)
            {
                return Err(format!(
                    "renaming {old} to {new} would change which declaration a reference uses"
                ));
            }
        }
    }
    let output = check::compiler(after)?;
    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        let reason = diagnostic
            .lines()
            .next()
            .unwrap_or("the project does not check");
        return Err(format!("RustV could not verify the rename. {reason}"));
    }
    Ok(())
}

pub(super) fn rename(
    index: &Index,
    source: &Document,
    token: usize,
    key: &Key,
    new: &str,
) -> Result<String> {
    if !allowed_name(new) {
        return Err("enter a RustV identifier that is not a reserved word".into());
    }
    let local = alias(index, source, token, key);
    let (keys, old) = if local {
        (BTreeSet::from([key.clone()]), source.word(token))
    } else {
        let keys = family(index, key).ok_or("choose a unique declaration in this project")?;
        (
            keys,
            index
                .find(key)
                .ok_or("missing declaration")?
                .1
                .name
                .as_str(),
        )
    };
    let mut changes = vec![];
    let mut after = Index {
        ownership: index.ownership.clone(),
        paths: index.files.keys().cloned().collect(),
        files: Default::default(),
        owned: index.owned.clone(),
    };
    #[cfg(rv_scanner)]
    for (path, doc) in &index.files {
        let (text, edits) = scanner::rv_editor_rename_document(
            doc.uri.clone(),
            doc.text.clone(),
            old.to_owned(),
            new.to_owned(),
            index.owned.contains(path),
            local,
            doc.uri == source.uri,
            doc.names.len() as u64,
            |i| doc.explicit_alias(i as usize),
            |i| doc.word(i as usize) == old,
            |i| reference_key(index, doc, i as usize).is_some_and(|k| keys.contains(&k)),
            |i| {
                let i = i as usize;
                (doc.offset(i) as u64, doc.end(i) as u64, doc.range(i))
            },
        )?;
        if let Some(edits) = edits {
            changes.push(edits);
        }
        after
            .files
            .insert(path.clone(), Document::new(doc.uri.clone(), text));
    }
    #[cfg(not(rv_scanner))]
    for (path, doc) in &index.files {
        let mut edits = vec![];
        let mut text = doc.text.clone();
        let mut next = text.len();
        for (i, name) in doc.names.iter().enumerate().rev() {
            if local && (doc.uri != source.uri || !doc.explicit_alias(i)) {
                continue;
            }
            if name != old || !reference_key(index, doc, i).is_some_and(|k| keys.contains(&k)) {
                continue;
            }
            if !index.owned.contains(path) {
                return Err("this rename would edit a project dependency".into());
            }
            let span = doc.offset(i)..doc.end(i);
            if span.end > next || doc.text.get(span.clone()) != Some(old) {
                return Err("this use has no unique editable source range".into());
            }
            next = span.start;
            text.replace_range(span, new);
            edits.push(format!(
                r#"{{"range":{},"newText":{}}}"#,
                doc.range(i),
                quote(new)
            ));
        }
        if !edits.is_empty() {
            edits.reverse();
            changes.push(format!("{}:[{}]", quote(&doc.uri), edits.join(",")));
        }
        after
            .files
            .insert(path.clone(), Document::new(doc.uri.clone(), text));
    }
    after.qualify();
    verify(index, &after, old, new)?;
    #[cfg(rv_scanner)]
    return Ok(scanner::rv_editor_workspace_edit(scanner::RvList::new(changes)));
    #[cfg(not(rv_scanner))]
    Ok(format!(r#"{{"changes":{{{}}}}}"#, changes.join(",")))
}
