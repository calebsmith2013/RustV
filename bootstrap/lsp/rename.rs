// SPDX-License-Identifier: GPL-3.0-only
//! Propose edits only when they keep existing references bound to the same
//! declarations and the complete edited project passes the SDK checker.
use super::{
    check,
    features::reference_key,
    index::{Definition, Document, Index, Key},
    protocol::quote,
    Result,
};
use std::collections::BTreeSet;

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
fn contract(index: &Index, doc: &Document, method: &Definition) -> Option<Key> {
    let Some(pos) = doc.contracts.get(&method.index) else {
        return Some(method.key.clone());
    };
    let Key::Item(ns, ty) = index.resolve(doc, *pos)? else {
        return None;
    };
    Some(Key::Method(ns, ty, method.name.clone()))
}

fn family(index: &Index, key: &Key) -> Option<BTreeSet<Key>> {
    let (doc, def) = index.find(key)?;
    if !allowed_name(&def.name)
        || matches!(key, Key::Module(..) | Key::Api(..))
        || matches!(key, Key::Item(ns, name) if ns.is_empty() && name == "main")
    {
        return None;
    }
    let mut keys = BTreeSet::from([key.clone()]);
    let parameter = def.kind == 13;
    let method = match key {
        Key::Method(..) => Some(def),
        Key::Binding(..) => doc
            .definitions
            .iter()
            .find(|d| d.kind == 6 && d.index < def.index && def.index < d.limit),
        _ => None,
    };
    if let Some(method) = method {
        let group = contract(index, doc, method)?;
        index.find(&group)?;
        for file in index.files.values() {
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

pub(super) fn prepare(index: &Index, doc: &Document, i: usize, key: &Key) -> String {
    if family(index, key).is_some() {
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

pub(super) fn rename(index: &Index, key: &Key, new: &str) -> Result<String> {
    if !allowed_name(new) {
        return Err("enter a RustV identifier that is not a reserved word".into());
    }
    let keys = family(index, key).ok_or("choose a unique declaration in this project")?;
    let old = &index.find(key).ok_or("missing declaration")?.1.name;
    let mut changes = vec![];
    let mut after = Index {
        paths: index.files.keys().cloned().collect(),
        files: Default::default(),
        owned: index.owned.clone(),
    };
    for (path, doc) in &index.files {
        let mut edits = vec![];
        let mut text = doc.text.clone();
        let mut next = text.len();
        for (i, name) in doc.names.iter().enumerate().rev() {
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
    verify(index, &after, old, new)?;
    Ok(format!(r#"{{"changes":{{{}}}}}"#, changes.join(",")))
}
