// SPDX-License-Identifier: GPL-3.0-only
#[cfg(rv_scanner)]
use super::super::scanner;
#[cfg(not(rv_scanner))]
use super::protocol::quote;
use super::{
    catalog::Catalog,
    index::{Document, Index, Key},
    protocol::Position,
    Result, Value, STANDARD_MODULES,
};
use std::collections::{BTreeMap, BTreeSet};

fn array(rows: impl Iterator<Item = String>) -> String {
    format!("[{}]", rows.collect::<Vec<_>>().join(","))
}

#[cfg(not(rv_scanner))]
fn completion(list: &mut BTreeMap<String, String>, name: &str, kind: u8, detail: &str, docs: &str) {
    completion_owner(list, name, kind, detail, docs, "");
}

#[cfg(not(rv_scanner))]
fn completion_owner(list: &mut BTreeMap<String, String>, name: &str, kind: u8, detail: &str, docs: &str, owner: &str) {
    let data = if owner.is_empty() { String::new() } else {
        format!(r#","data":{{"rustvSdkOwner":{}}}"#, quote(owner))
    };
    list.insert(name.to_owned(), format!(
        r#"{{"label":{},"kind":{kind},"detail":{},"documentation":{}{data}}}"#,
        quote(name), quote(detail), quote(docs),
    ));
}

#[cfg(not(rv_scanner))]
fn import_completion(list: &mut BTreeMap<String, String>, name: &str, kind: u8, signature: &str,
                     docs: &str, module: &str, range: &str, insertion: &str) {
    let detail = format!("{signature} (import std {module})");
    list.insert(name.to_owned(), format!(
        r#"{{"label":{},"kind":{kind},"detail":{},"documentation":{},"additionalTextEdits":[{{"range":{range},"newText":{}}}]}}"#,
        quote(name), quote(&detail), quote(docs), quote(insertion),
    ));
}

// In a type position a qualified name denotes a type, even when the
// library exports a constructor with exactly the same name.
#[cfg(rv_scanner)]
fn library_type_slot(doc: &Document, module: usize) -> bool {
    scanner::rv_editor_library_type(module as u64, |i| doc.word(i as usize).to_owned())
}

#[cfg(not(rv_scanner))]
fn library_type_slot(doc: &Document, module: usize) -> bool {
    let words = &doc.names[..module];
    if let [.., prev, last] = words {
        if prev == "-" && last == ">" { return true; }
        if last == "<" && (prev == ":" || prev.starts_with(|c: char| c.is_ascii_uppercase())
            || matches!(prev.as_str(), "option" | "result" | "array" | "list" | "map" | "set" | "box"))
        { return true; }
    }
    let start = words.iter().rposition(|s| matches!(s.as_str(), ";" | "{" | "}")).map_or(0, |i| i + 1);
    let context = &words[start..];
    if context.iter().any(|s| s == "type") { return true; }
    if context.iter().any(|s| s == "=") { return false; }
    context.iter().any(|s| matches!(s.as_str(), "struct" | "enum" | "fn"))
        || context.iter().any(|s| s == "let") && context.iter().any(|s| s == ":")
}

#[cfg(rv_scanner)]
fn qualified_module(
    list: &mut BTreeMap<String, String>, api: &Catalog, module: &str, prefix: &str,
    bound: bool, implementation: bool, annotation: bool, insertion: Option<(String, String)>,
) {
    use scanner::rv_EditorMemberKind as Group;
    let path = format!("{module}.");
    let mut traits = api.traits.iter().filter(|(group, _)| *group == module);
    let mut types = api.types.range(path.clone()..);
    let mut entries = api.entries.range(path.clone()..);
    let mut enums = api.enums.range(path.clone()..);
    let local = |key: &String| key.strip_prefix(&path).map(str::to_owned);
    scanner::rv_editor_qualified_module(
        module.to_owned(), prefix.to_owned(), bound, implementation, annotation, insertion,
        |group| match group {
            Group::v_Trait => traits.next().map(|(_, name)| (*name).to_owned()),
            Group::v_Type => types.next().and_then(|(key, _)| local(key)),
            Group::v_Call => entries.next().and_then(|(key, _)| local(key)),
            Group::v_Enum => enums.next().and_then(|(key, _)| local(key)),
        },
        |group, key| match group {
            Group::v_Trait => (api.types[&key].clone(), String::new()),
            Group::v_Type => (api.types[&key].clone(), api.warning(&key).to_owned()),
            Group::v_Call => {
                let item = &api.entries[&key];
                (item.signature.clone(), api.summary(&key, item).clone())
            }
            Group::v_Enum => (api.type_detail(&key).unwrap(), api.warning(&key).to_owned()),
        },
        |name, item| { list.insert(name, item); },
    );
}

#[cfg(not(rv_scanner))]
fn library_members(api: &Catalog, module: &str, types: bool, mut add: impl FnMut(&str, u8, &str, &str)) {
    let path = format!("{module}.");
    if types {
        for (key, ty) in api.types.range(path.clone()..).take_while(|(k, _)| k.starts_with(&path)) {
            if !ty.starts_with("trait ") { add(&key[path.len()..], 25, ty, api.warning(key)); }
        }
    } else {
        for (key, item) in api.entries.range(path.clone()..).take_while(|(k, _)| k.starts_with(&path)) {
            add(&key[path.len()..], 3, &item.signature, api.summary(key, item));
        }
        for key in api.enums.range(path.clone()..).map(|(k, _)| k).take_while(|k| k.starts_with(&path)) {
            add(&key[path.len()..], 13, &api.type_detail(key).unwrap(), api.warning(key));
        }
    }
}

#[cfg(not(rv_scanner))]
fn bound_slot(before: &str) -> Option<(Option<&str>, &str)> {
    let tail = before.rsplit(['{', '}', ';']).next()?;
    if let Some((declaration, predicates)) = tail.rsplit_once("where") {
        if declaration.ends_with(char::is_whitespace) && predicates.starts_with(char::is_whitespace)
            && declaration.contains('<')
        {
            let (_, bounds) = predicates.rsplit(',').next()?.split_once(':')?;
            return (bounds.trim().is_empty() || bounds.trim_end().ends_with('+'))
                .then_some((None, bounds));
        }
    }
    if let Some((header, bounds)) = tail.split_once(':') {
        let mut words = header.split_whitespace().rev();
        let name = words.next();
        if words.next() == Some("trait") && !bounds.contains(['<', '>', '(', ')', '=']) {
            return (bounds.trim().is_empty() || bounds.trim_end().ends_with('+')).then_some((name, bounds));
        }
    }
    let (header, parameters) = before.rsplit_once('<')?;
    if parameters.contains(['>', '(', ')', '{', '}', ';', '=']) {
        return None;
    }
    let mut words = header.split_whitespace().rev();
    if words.next() != Some("impl") && !matches!(words.next(), Some("fn" | "struct" | "enum")) {
        return None;
    }
    let (_, bounds) = parameters.rsplit(',').next()?.split_once(':')?;
    (bounds.trim().is_empty() || bounds.trim_end().ends_with('+')).then_some((None, bounds))
}

#[cfg(rv_scanner)]
use super::super::scanner::rv_EditorZone as Zone;

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
enum Zone {
    v_Bounds(Option<String>, String), v_Standard, v_Local, v_Variants,
    v_Member(String, bool, bool), v_Scope(bool),
}

#[cfg(not(rv_scanner))]
fn completion_context(source: &str) -> (String, u64, Zone) {
    let prefix = source
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .unwrap_or("");
    let before = &source[..source.len() - prefix.len()];
    let line = before.rsplit(['\n', ';']).next().unwrap_or("").trim();
    let context = before.trim_end();
    let zone = if let Some((owner, bounds)) = bound_slot(before) {
        Zone::v_Bounds(owner.map(str::to_owned), bounds.to_owned())
    } else if line == "use std" {
        Zone::v_Standard
    } else if line == "use local" {
        Zone::v_Local
    } else if context.ends_with("::") {
        Zone::v_Variants
    } else if let Some(left) = context.strip_suffix('.') {
        let alias = left
            .trim_end()
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap_or("");
        let prior = left.trim_end().strip_suffix(alias).unwrap_or("");
        let bound = bound_slot(prior).is_some();
        let implementation = prior.split_whitespace().last() == Some("impl");
        Zone::v_Member(alias.to_owned(), bound, implementation)
    } else {
        Zone::v_Scope(context.ends_with([':', '<']) || context.ends_with("->"))
    };
    (prefix.to_owned(), before.len() as u64, zone)
}

#[cfg(rv_scanner)]
fn complete_variants(
    doc: &Document, index: &Index, api: &Catalog, i: usize, range: &str, prefix: &str,
) -> Option<String> {
    let subject = index.variant_subject(doc, i, !range.is_empty())?;
    let mut list = BTreeMap::new();
    let mut add = |name: &str, detail: &str, docs: &str, owner: &str| {
        if !prefix.is_empty() && !scanner::rv_editor_completion_matches(name.to_owned(), prefix.to_owned()) {
            return;
        }
        list.insert(name.to_owned(), scanner::rv_editor_variant_completion(
            name.to_owned(), detail.to_owned(), docs.to_owned(), owner.to_owned(), range.to_owned(),
        ));
    };
    match subject {
        Key::v_Api(key) => {
            for name in api.enums.get(&key)? {
                add(name, &format!("{key}::{name}"), api.warning(&key), &key);
            }
        }
        Key::v_Item(ns, ty) => {
            for file in index.files.values().filter(|file| file.namespace == ns) {
                for def in &file.definitions {
                    if matches!(&def.key, Key::v_Variant(_, owner, _) if owner == &ty) {
                        add(&def.name, &def.detail, &def.docs, "");
                    }
                }
            }
        }
        _ => return None,
    }
    let mut entries = list.into_iter();
    Some(scanner::rv_editor_completion_result(prefix.to_owned(), scanner::RvList::new(vec![]), || entries.next()))
}

#[cfg(rv_scanner)]
fn receiver_items(list: &mut BTreeMap<String, String>, index: &Index, doc: &Document,
                  namespace: &str, owner: &str, through_type: bool, prefix: &str) {
    if !through_type {
        let inherited = index.inherited(namespace, owner);
        let mut rows = inherited.iter().enumerate();
        scanner::rv_editor_receiver_items(
            prefix.to_owned(), false, true,
            || rows.next().map(|(i, (_, d))| (i as u64, d.name.clone(), d.kind as u64)),
            |i| {
                let (source, d) = inherited[i as usize];
                doc.namespace == source.namespace || index.public(source, d)
            },
            |_| false,
            |i| {
                let d = inherited[i as usize].1;
                (d.detail.clone(), d.docs.clone())
            },
            |name, item| { list.insert(name, item); },
        );
    }
    for source in index.files.values().filter(|file| file.namespace == namespace) {
        let mut rows = source.definitions.iter().enumerate().filter(|(_, d)| {
            matches!(&d.key, Key::v_Method(_, ty, _) | Key::v_Field(_, ty, _) if ty == owner)
        });
        scanner::rv_editor_receiver_items(
            prefix.to_owned(), through_type, false,
            || rows.next().map(|(i, d)| (i as u64, d.name.clone(), d.kind as u64)),
            |i| doc.namespace == namespace || index.public(source, &source.definitions[i as usize]),
            |i| source.associated(&source.definitions[i as usize]),
            |i| {
                let d = &source.definitions[i as usize];
                (d.detail.clone(), d.docs.clone())
            },
            |name, item| { list.insert(name, item); },
        );
    }
}

#[cfg(rv_scanner)]
fn project_items(list: &mut BTreeMap<String, String>, file: &Document, prefix: &str,
                 public_only: bool, binding: Option<usize>) {
    let mut items = file.definitions.iter().enumerate().filter(|(_, def)| {
        if binding.is_some() { def.kind == 13 } else { matches!(def.key, Key::v_Item(..)) }
    });
    scanner::rv_editor_project_choices(
        prefix.to_owned(), binding.is_some(),
        || items.next().map(|(i, d)| (i as u64, d.name.clone(), d.kind as u64)),
        |i| {
            let d = &file.definitions[i as usize];
            binding.map_or(!public_only || d.public, |at| file.visible(d, at))
        },
        |i| {
            let d = &file.definitions[i as usize];
            (d.detail.clone(), d.docs.clone())
        },
        |name, item| { list.insert(name, item); },
    );
}

// Lend lookups to the RustV selector in priority order. Only build
// entries for the chosen path and materialize each type slot once.
#[cfg(rv_scanner)]
fn member_menu(doc: &Document, index: &Index, api: &Catalog, offset: usize, before: &str,
               alias: &str, prefix: String, bound: bool, implementation: bool) -> String {
    use scanner::rv_EditorMember as Member;
    let count = doc.starts.partition_point(|&n| n < before.len());
    let (path, receiver) = scanner::rv_editor_member_path(
        count as u64, alias.to_owned(), bound, implementation,
        |i| doc.binding_at(alias, i as usize).is_some(), || doc.imports.get(alias).cloned(),
        |i| library_type_slot(doc, i as usize),
        |i| before.ends_with('.') && doc.end(i as usize) == before.len() - 1,
        |i| {
            let range = doc.lines.range(&doc.text, before.len() - 1, offset);
            complete_variants(doc, index, api, i as usize, &range, &prefix)
        },
        || index.files.values().any(|f| f.definitions.iter().any(|d| d.kind != 13 && d.name == alias)),
        |i| doc.word(i as usize) == alias, || before.to_owned(),
    );
    let mut list = BTreeMap::new();
    match path {
        Member::v_Empty => return "[]".into(),
        Member::v_Variants(items) => return items,
        Member::v_Local(module) => {
            for file in index.files.values().filter(|d| d.namespace == module) {
                project_items(&mut list, file, &prefix, doc.namespace != module, None);
            }
        }
        Member::v_Standard(module, types) => {
            qualified_module(&mut list, api, &module, &prefix, bound, implementation, types, None);
        }
        Member::v_Core(at) => {
            let end = at as usize;
            let range = doc.lines.range(&doc.text, doc.starts[end], offset);
            let mut entries = api.entries.iter().filter(|(name, _)| !name.contains('.'));
            return scanner::rv_editor_core_result(
                alias.to_owned(), prefix, range,
                || entries.next().map(|(name, item)| (name.clone(), item.signature.clone(), api.summary(name, item).clone())),
                |name| doc.binding_at(&name, end).is_some() || doc.imports.contains_key(&name)
                    || index.files.values().any(|file| {
                        (file.namespace == doc.namespace || file.namespace.is_empty())
                            && file.definitions.iter().any(|d| matches!(d.key, Key::v_Item(..)) && d.name == name)
                    }),
            );
        }
        Member::v_Receiver(at, offer_import, types) => {
            let end = at as usize;
            if offer_import {
                if let Some(import) = super::fixes::import(doc, alias) {
                    let range = doc.lines.range(&doc.text, import.span.start, import.span.end);
                    qualified_module(&mut list, api, alias, &prefix, false, false, types, Some((range, import.text)));
                }
            }
            let (receivers, library) = index.member_receivers(doc, end);
            let known = library.as_ref().and_then(|name| api.fields.get_key_value(name));
            if let Some((owner, fields)) = known.or_else(|| standard_fields(api, index, doc, end)) {
                let mut rows = fields.iter();
                scanner::rv_editor_sdk_fields(
                    prefix.clone(), owner.clone(), || rows.next().map(|(key, ty)| (key.clone(), ty.clone())),
                    || api.warning(owner).to_owned(), |name, item| { list.insert(name, item); },
                );
            }
            let through_type = index.type_path(doc, end).is_some();
            for (ns, owner) in receivers {
                receiver_items(&mut list, index, doc, &ns, &owner, through_type, &prefix);
            }
        }
    }
    let recent = if let Some(at) = receiver.filter(|_| list.len() > 1) {
        let at = at as usize;
        // Locate same-named bindings once per menu, including local shadows.
        let bindings: Vec<_> = doc.definitions.iter().rev()
            .filter(|d| d.kind == 13 && d.name == alias).collect();
        let binding = |i| bindings.iter().find(|d| doc.visible(d, i)).map(|d| d.index);
        let current = binding(at);
        scanner::rv_editor_recent_members(
            at as u64, alias.to_owned(), prefix.clone(),
            |i| doc.word(i as usize) == ".", |i| doc.word(i as usize).to_owned(),
            |i| binding(i as usize) == current, scanner::RvList::new(list.keys().cloned().collect()),
        )
    } else { scanner::RvList::new(vec![]) };
    let mut choices = list.into_iter();
    scanner::rv_editor_completion_result(prefix, recent, || choices.next())
}

fn complete(doc: &Document, index: &Index, api: &Catalog, offset: usize) -> String {
    let source = &doc.text[..offset];
    #[cfg(rv_scanner)]
    {
        let prior = doc.starts.partition_point(|&n| n < offset).checked_sub(1);
        let start = prior.map_or(0, |i| doc.starts[i]);
        let token = prior.map_or("", |i| doc.word(i));
        if !scanner::rv_editor_code_at(source[start..].to_owned(), token.to_owned()) {
            return "[]".to_owned();
        }
    }
    #[cfg(rv_scanner)]
    let (prefix, length, zone) = scanner::rv_editor_completion_context(source.to_owned());
    #[cfg(not(rv_scanner))]
    let (prefix, length, zone) = completion_context(source);
    let before = &source[..length as usize];
    let mut list = BTreeMap::new();
    #[cfg(not(rv_scanner))]
    let matches = |_: &str| true;
    if let Zone::v_Bounds(owner, bounds) = zone {
        #[cfg(rv_scanner)]
        {
            let (direct, roots) = scanner::rv_editor_bound_roots(
                bounds, doc.namespace.clone(),
                |alias| doc.imports.get(&alias).and_then(|(local, module)| local.then(|| module.clone())),
            );
            let (known, mut active) = index.trait_bounds(roots.into_vec());
            active.extend(direct.as_slice().iter().map(String::as_str));
            let parent = owner.map(|name| (doc.namespace.clone(), name));
            let mut excluded = index.excluded_traits(parent, &active);
            excluded.extend(known);
            let pairs = |items: &[(&str, &str)]| scanner::RvList::new(
                items.iter().map(|&(a, b)| (a.to_owned(), b.to_owned())).collect(),
            );
            let mut traits = index.files.values().flat_map(|file| {
                file.definitions.iter().filter(|d| d.kind == 11).map(move |d| (file, d))
            });
            let choices = scanner::rv_editor_bound_choices(
                doc.namespace.clone(), scanner::RvList::new(active.into_iter().map(str::to_owned).collect()),
                scanner::RvList::new(doc.imports.iter().map(|(alias, (local, module))| {
                    (alias.clone(), *local, module.clone())
                }).collect()),
                pairs(super::super::constraints::BOUNDS), pairs(&api.traits),
                |key| api.types[&key].clone(),
                || {
                    let (file, d) = traits.next()?;
                    Some((file.namespace.clone(), d.name.clone(), d.public, d.detail.clone(), d.docs.clone()))
                },
                |module, name| excluded.contains(&(module, name)),
            );
            list.extend(choices.into_vec());
        }
        #[cfg(not(rv_scanner))]
        {
            let direct = bounds.split('+').map(str::trim).filter(|word| !word.is_empty());
            let roots = direct.clone().filter_map(|bound| {
                if let Some((alias, name)) = bound.split_once('.') {
                    let (true, module) = doc.imports.get(alias.trim())? else { return None };
                    Some((module.clone(), name.trim().to_owned()))
                } else {
                    Some((doc.namespace.clone(), bound.to_owned()))
                }
            }).collect();
            let (known, mut active) = index.trait_bounds(roots);
            active.extend(direct.clone());
            let parent = owner.map(|name| (doc.namespace.clone(), name.to_owned()));
            let mut excluded = index.excluded_traits(parent, &active);
            excluded.extend(known);
            for &(name, detail) in super::super::constraints::BOUNDS {
                // Completion also offers traits the user can import.
                let available = active.iter()
                    .all(|word| super::super::obligations::adds_bound(word, name));
                if available {
                    completion(&mut list, name, 14, detail, "");
                }
            }
            for &(module, name) in &api.traits {
                if let Some((alias, _)) = doc.imports.iter()
                    .filter(|(_, (local, group))| !local && group == module)
                    .min_by_key(|(alias, _)| alias.as_str() == module)
                {
                    let path = format!("{alias}.{name}");
                    let full = format!("{module}.{name}");
                    if !active.contains(path.as_str()) && !active.contains(full.as_str()) {
                        completion(&mut list, &path, 8, &api.types[&full], "");
                    }
                }
            }
            for file in index.files.values() {
                for d in file.definitions.iter().filter(|d| d.kind == 11) {
                    let name = if file.namespace == doc.namespace || file.namespace.is_empty() {
                        d.name.clone()
                    } else if let Some((alias, _)) = doc.imports.iter().find(|(_, (local, module))| {
                        *local && d.public && module == &file.namespace
                    }) {
                        format!("{alias}.{}", d.name)
                    } else { continue };
                    let key = (file.namespace.clone(), d.name.clone());
                    if excluded.contains(&key) || active.contains(name.as_str()) { continue; }
                    completion(&mut list, &name, 8, &d.detail, &d.docs);
                }
            }
        }
    } else if matches!(zone, Zone::v_Standard) {
        #[cfg(rv_scanner)]
        {
            let mut modules = STANDARD_MODULES.iter();
            scanner::rv_editor_module_names(
                false, prefix.clone(), || modules.next().map(|(name, _)| name.to_string()),
                |name| api.warning(&name).to_owned(), |name, item| { list.insert(name, item); },
            );
        }
        #[cfg(not(rv_scanner))]
        for (name, _) in STANDARD_MODULES {
            if !matches(name) { continue; }
            completion(&mut list, name, 9, "Standard module", api.warning(name));
        }
    } else if matches!(zone, Zone::v_Local) {
        #[cfg(rv_scanner)]
        {
            let mut files = index.files.values();
            scanner::rv_editor_module_names(
                true, prefix.clone(), || files.next().map(|file| file.namespace.clone()),
                |_| String::new(), |name, item| { list.insert(name, item); },
            );
        }
        #[cfg(not(rv_scanner))]
        for file in index.files.values().filter(|d| !d.namespace.is_empty()) {
            completion(&mut list, &file.namespace, 9, "Local module", "");
        }
    } else if matches!(zone, Zone::v_Variants) {
        let i = doc.starts.partition_point(|&n| n < before.len());
        #[cfg(rv_scanner)]
        return complete_variants(doc, index, api, i, "", &prefix).unwrap_or_else(|| "[]".into());
        #[cfg(not(rv_scanner))]
        if let Some(Key::v_Api(owner)) = i.checked_sub(3).and_then(|at| index.resolve(doc, at)) {
            if let Some(variants) = api.enums.get(&owner) {
                for name in variants {
                    completion_owner(&mut list, name, 20, &format!("{owner}::{name}"), api.warning(&owner), &owner);
                }
            }
        } else if let Some((ns, ty)) = index.variant_owner(doc, i) {
            for file in index.files.values().filter(|f| f.namespace == ns) {
                for def in &file.definitions {
                    if matches!(&def.key, Key::v_Variant(_, owner, _) if owner == &ty) {
                        completion(&mut list, &def.name, 20, &def.detail, &def.docs);
                    }
                }
            }
        }
    } else if let Zone::v_Member(alias, bound, implementation) = zone {
        #[cfg(rv_scanner)]
        return member_menu(doc, index, api, offset, before, &alias, prefix, bound, implementation);
        #[cfg(not(rv_scanner))]
        {
            let alias = alias.as_str();
            let owner = doc.starts.partition_point(|&n| n < before.len()).checked_sub(2);
            let shadowed = owner.is_some_and(|i| doc.binding_at(alias, i).is_some());
            if let Some((local, module)) = doc.imports.get(alias).filter(|_| !shadowed) {
                if *local {
                    for file in index.files.values().filter(|d| &d.namespace == module) {
                        for d in &file.definitions {
                            if matches!(d.key, Key::v_Item(..)) && matches(&d.name) && (d.public || &doc.namespace == module)
                            {
                                completion(
                                    &mut list,
                                    &d.name,
                                    completion_kind(d.kind),
                                    &d.detail,
                                    &d.docs,
                                );
                            }
                        }
                    }
                } else {
                    let position = doc.starts.partition_point(|&n| n < before.len()).saturating_sub(2);
                    if bound || implementation {
                        for &(group, name) in &api.traits {
                            if group == module {
                                completion(&mut list, name, 8, &api.types[&format!("{group}.{name}")], "");
                            }
                        }
                    }
                    if !bound {
                        library_members(api, module, library_type_slot(doc, position) || implementation, |name, kind, detail, docs| {
                            if matches(name) { completion(&mut list, name, kind, detail, docs); }
                        });
                    }
                }
            } else if let Some(end) = owner {
                if !shadowed
                    && !alias.is_empty()
                    && !index.files.values().any(|f| {
                        f.definitions
                            .iter()
                            .any(|d| d.kind != 13 && d.name == alias)
                    })
                {
                    if let Some(import) = super::fixes::import(doc, alias) {
                        let range = doc
                            .lines
                            .range(&doc.text, import.span.start, import.span.end);
                        library_members(api, alias, library_type_slot(doc, end), |name, kind, signature, docs| {
                            if !matches(name) { return; }
                            import_completion(&mut list, name, kind, signature, docs, alias, &range, &import.text);
                        });
                    }
                }
                let (receivers, library) = (index.receivers(doc, end), None::<String>);
                let known = library.as_ref().and_then(|name| api.fields.get_key_value(name));
                let fields = known.or_else(|| standard_fields(api, index, doc, end));
                if let Some((owner, fields)) = fields {
                    for (field, ty) in fields.iter().filter(|(field, _)| matches(field)) {
                        completion_owner(&mut list, field, 5, &format!("{ty} {field}"), api.warning(owner), owner);
                    }
                }
                let through_type = index.type_path(doc, end).is_some();
                for (ns, owner) in receivers {
                    if !through_type {
                        for (file, def) in index.inherited(&ns, &owner) {
                            if doc.namespace == file.namespace || index.public(file, def) {
                                completion(&mut list, &def.name, 2, &def.detail, &def.docs);
                            }
                        }
                    }
                    for file in index.files.values().filter(|d| d.namespace == ns) {
                        for d in &file.definitions {
                            if matches!(&d.key, Key::v_Method(_, ty, _) | Key::v_Field(_, ty, _) if ty == &owner)
                                && (doc.namespace == ns || index.public(file, d))
                                && through_type == file.associated(d)
                            {
                                let kind = if d.kind == 8 { 5 } else if through_type { 3 } else { 2 };
                                completion(&mut list, &d.name, kind, &d.detail, &d.docs);
                            }
                        }
                    }
                }
            }
        }
    } else {
        #[cfg(not(rv_scanner))]
        for name in doc.imports.keys().filter(|name| matches(name)) {
            completion(&mut list, name, 9, "Imported module", "");
        }
        #[cfg(not(rv_scanner))]
        for (key, item) in api.entries.iter().filter(|(k, _)| !k.contains('.') && matches(k)) {
            completion(&mut list, key, 3, &item.signature, api.summary(key, item));
        }
        let Zone::v_Scope(annotation) = zone else { unreachable!() };
        #[cfg(rv_scanner)]
        {
            let mut imports = doc.imports.keys();
            let mut builtins = api.entries.keys().filter(|name| !name.contains('.'));
            scanner::rv_editor_scope_base(
                prefix.clone(), annotation, || imports.next().cloned(), || builtins.next().cloned(),
                |name| {
                    let item = &api.entries[&name];
                    (item.signature.clone(), api.summary(&name, item).clone())
                },
                |name| api.entries.contains_key(&name), |name, item| { list.insert(name, item); },
            );
        }
        #[cfg(not(rv_scanner))]
        {
            for name in [
                "fn", "host", "impl", "trait", "where", "private", "defer", "self", "const", "let", "mut", "copy", "eq", "ord", "hash", "struct", "enum", "type", "use", "std", "local",
                "module", "pub", "for", "while", "loop", "try", "if", "else", "in", "match", "return", "continue",
                "break", "spawn", "true", "false",
            ] {
                completion(&mut list, name, 14, "RustV keyword", "");
            }
            // box, list, set, map and path double as constructors. Keep their call
            // signatures visible in expressions and the type in annotations.
            for name in [
                "int", "i64", "u8", "u16", "u32", "i8", "i16", "i32", "f32", "f64", "text", "bool", "path", "bytes", "unit", "array", "list", "map",
                "set", "result", "option", "box", "Mount", "Space",
            ] {
                if annotation || !api.entries.contains_key(name) {
                    completion(&mut list, name, 25, "RustV type", "");
                }
            }
        }
        let i = doc.starts.partition_point(|&n| n < offset);
        for file in index
            .files
            .values()
            .filter(|d| d.namespace == doc.namespace || d.namespace.is_empty())
        {
            #[cfg(rv_scanner)]
            project_items(&mut list, file, &prefix, false, None);
            #[cfg(not(rv_scanner))]
            for d in &file.definitions {
                if matches!(d.key, Key::v_Item(..)) && matches(&d.name) {
                    completion(
                        &mut list,
                        &d.name,
                        completion_kind(d.kind),
                        &d.detail,
                        &d.docs,
                    );
                }
            }
        }
        #[cfg(rv_scanner)]
        project_items(&mut list, doc, &prefix, false, Some(i));
        #[cfg(not(rv_scanner))]
        for d in &doc.definitions {
            if d.kind == 13 && matches(&d.name) && doc.visible(d, i) {
                completion(&mut list, &d.name, 6, &d.detail, &d.docs);
            }
        }
        let at = doc.starts.partition_point(|&n| n < before.len());
        #[cfg(rv_scanner)]
        argument_names(&mut list, index, api, doc, at, &prefix);
        #[cfg(not(rv_scanner))]
        argument_names(&mut list, index, api, doc, at);
        #[cfg(rv_scanner)]
        {
            let extra = scanner::rv_editor_module_items(
                prefix.clone(), scanner::RvList::new(STANDARD_MODULES.iter().map(|(m, _)| m.to_string()).collect()),
                at.checked_sub(1).map_or("", |i| doc.word(i)).to_owned(),
                !doc.namespace.is_empty(), doc.word(2) == ";", doc.text.clone(),
                doc.offset(0) as u64, doc.end(2) as u64, length,
                |pos| doc.lines.range(&doc.text, pos as usize, pos as usize),
                |name| {
                    let visible = list.contains_key(&name) || doc.imports.values().any(|(_, module)| module == &name);
                    (!visible).then(|| api.warning(&name).to_owned())
                },
            );
            list.extend(extra.into_vec());
        }
        #[cfg(not(rv_scanner))]
        if !matches!(at.checked_sub(1).map(|i| doc.word(i)),
            Some("use" | "as" | "let" | "fn" | "struct" | "enum" | "trait" | "const" | "module" | "type")) {
            let prefix = prefix.to_ascii_lowercase();
            for &(name, _) in STANDARD_MODULES {
                if !name.starts_with(&prefix) || list.contains_key(name)
                    || doc.imports.values().any(|(_, imported)| imported == name) { continue; }
                let Some(edit) = super::fixes::import(doc, name) else { continue; };
                if edit.span.start >= before.len() { continue; }
                let range = doc.lines.range(&doc.text, edit.span.start, edit.span.end);
                import_completion(&mut list, name, 9, "Standard module", api.warning(name), name, &range, &edit.text);
            }
        }
    }
    #[cfg(rv_scanner)]
    {
        let mut choices = list.into_iter();
        scanner::rv_editor_completion_result(prefix, scanner::RvList::new(vec![]), || choices.next())
    }
    #[cfg(not(rv_scanner))]
    array(
        list.into_iter()
            .filter(|(s, _)| s.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(&prefix)))
            .map(|(_, v)| v),
    )
}

// A named argument is useful at the start of an argument slot. Exclude
// positional arguments already filled and labels already supplied.
#[cfg(rv_scanner)]
fn argument_names(list: &mut BTreeMap<String, String>, index: &Index, api: &Catalog,
                  doc: &Document, at: usize, prefix: &str) {
    use scanner::rv_EditorParameters as Parameters;
    let items = scanner::rv_editor_argument_choices(
        at as u64, doc.names.len() as u64, prefix.to_owned(),
        |i| doc.word(i as usize).to_owned(),
        |i| doc.callback_headers.get(&(i as usize)).map(|&open| open as u64),
        |callee| {
            let key = index.resolve(doc, callee as usize)?;
            if let Some((source, def)) = index.find(&key) {
                return Some(Parameters::v_Project(
                    def.kind as u64, source.uri == doc.uri, def.index as u64,
                    scanner::RvList::new(def.params.clone()),
                ));
            }
            let Key::v_Api(name) = key else { return None };
            super::super::semantic_types::standard_labels(&name)?;
            Some(Parameters::v_Library(scanner::RvList::new(api.entries.get(&name)?.params.clone())))
        },
    );
    list.extend(items.into_vec());
}

#[cfg(not(rv_scanner))]
fn argument_names(list: &mut BTreeMap<String, String>, index: &Index, api: &Catalog, doc: &Document, at: usize) {
    if at == 0 || !matches!(doc.word(at - 1), "(" | ",") {
        return;
    }
    let Some((callee, count, first)) = call_site(doc, at) else {
        return;
    };
    if at != first || label_at(doc, at) {
        return;
    }
    let Some(key) = index.resolve(doc, callee) else {
        return;
    };
    let params = if let Some((source, def)) = index.find(&key) {
        if !matches!(def.kind, 6 | 12) || (source.uri == doc.uri && def.index == callee) {
            return;
        }
        &def.params
    } else if let Key::v_Api(name) = key {
        if super::super::semantic_types::standard_labels(&name).is_none() { return; }
        let Some(entry) = api.entries.get(&name) else { return; };
        &entry.params
    } else {
        return;
    };
    let mut labels = Vec::new();
    let mut positional = count;
    // Ignore labels in nested calls. Include later arguments when
    // completing at an earlier slot in an existing call.
    let mut depth = 0usize;
    for i in callee + 1..doc.names.len() {
        match doc.word(i) {
            "(" => depth += 1,
            ")" if depth <= 1 => break,
            ")" => depth -= 1,
            ";" if depth == 1 => break,
            _ if depth == 1
                && label_at(doc, i)
                && call_site(doc, i).is_some_and(|(slot, _, _)| slot == callee) =>
            {
                labels.push(doc.word(i));
                if i < at {
                    positional = positional.saturating_sub(1);
                }
            }
            _ => (),
        }
    }
    for param in params.iter().skip(positional) {
        let Some(name) = param
            .split('=')
            .next()
            .and_then(|p| p.split_whitespace().last())
        else {
            continue;
        };
        if !labels.contains(&name) {
            let label = format!("{name}:");
            list.insert(
                label.clone(),
                format!(
                    r#"{{"label":{},"kind":5,"detail":{},"documentation":"","insertText":{}}}"#,
                    quote(&label),
                    quote(param),
                    quote(&format!("{label} "))
                ),
            );
        }
    }
}

#[cfg(rv_scanner)]
fn standard_fields<'a>(
    api: &'a Catalog,
    index: &Index,
    doc: &Document,
    end: usize,
) -> Option<(&'a String, &'a BTreeMap<String, String>)> {
    let name = scanner::rv_editor_field_receiver(
        end as u64,
        |i| doc.binding_at(doc.word(i as usize), i as usize).map(|def| def.index as u64),
        |i| doc.word(i as usize).to_owned(),
        |i| type_arguments_start(doc, i as usize).map(|start| start as u64),
        |i| doc.initializer_last(i as usize).map(|last| last as u64),
        |i| match index.resolve(doc, i as usize)? {
            Key::v_Api(name) => Some(name),
            _ => None,
        },
        |name| api.entries.get(&name).map(|item| (item.output.clone(), item.needs_await)),
        |i| index.callback_source(doc, i as usize),
        |i, close, path| index.result_source(doc, i, close, path, None),
    )?;
    api.fields.get_key_value(&name)
}

#[cfg(not(rv_scanner))]
fn standard_fields<'a>(
    api: &'a Catalog,
    index: &Index,
    doc: &Document,
    end: usize,
) -> Option<(&'a String, &'a BTreeMap<String, String>)> {
    // Resolve the final name for both core types and module paths. A
    // project function called space must still shadow the core operation.
    let standard = |i| match index.resolve(doc, i)? {
        Key::v_Api(name) => Some(name),
        _ => None,
    };
    let mut last = end;
    if let Some(binding) = doc.binding_at(doc.word(end), end) {
        let i = binding.index;
        if doc.word(i + 1) == ":" {
            let name = if doc.word(i + 3) == "." { i + 4 } else { i + 2 };
            return api.fields.get_key_value(&standard(name)?);
        }
        if doc.word(i + 1) != "=" {
            let mut name = i.checked_sub(1)?;
            if doc.word(name) == ">" {
                name = type_open(doc, name)?.checked_sub(1)?;
            }
            return api.fields.get_key_value(&standard(name)?);
        }
        last = doc.initializer_last(i)?;
    }
    let unwrap = doc.word(last) == "?";
    if unwrap {
        last = last.checked_sub(1)?;
    }
    let callee = |mut end: usize| -> Option<usize> {
        if doc.word(end) != ")" { return None; }
        let mut depth = 1;
        while depth > 0 {
            end = end.checked_sub(1)?;
            match doc.word(end) {
                ")" => depth += 1,
                "(" => depth -= 1,
                _ => (),
            }
        }
        let before_args = end.checked_sub(1)?;
        if doc.word(before_args) == ">" {
            type_arguments_start(doc, before_args)?.checked_sub(1)
        } else {
            Some(before_args)
        }
    };
    let mut call = callee(last)?;
    let awaited = doc.word(call) == "await_rust";
    if awaited {
        last = last.checked_sub(1)?;
        if doc.word(last) == "," { last = last.checked_sub(1)?; }
        call = callee(last)?;
    }
    let item = api.entries.get(&standard(call)?)?;
    if item.needs_await != awaited { return None; }
    let mut ty = item.output.as_str();
    if unwrap {
        ty = ty
            .strip_prefix("result<")
            .or_else(|| ty.strip_prefix("option<"))?
            .strip_suffix('>')?;
    }
    api.fields.get_key_value(ty.split('<').next()?)
}

#[cfg(not(rv_scanner))]
fn completion_kind(symbol: u8) -> u8 {
    match symbol {
        12 => 3,
        23 => 22,
        10 => 13,
        11 => 8,
        14 => 21,
        26 => 25,
        2 => 9,
        _ => 6,
    }
}

// Skip type arguments on calls and collection literals. A comparison or right
// shift in a neighboring expression must not hide the enclosing call.
#[cfg(rv_scanner)]
pub(super) fn type_arguments_start(doc: &Document, close: usize) -> Option<usize> {
    scanner::rv_editor_arguments(close as u64, |i| doc.word(i as usize).to_owned())
        .map(|i| i as usize)
}

#[cfg(not(rv_scanner))]
pub(super) fn type_arguments_start(doc: &Document, close: usize) -> Option<usize> {
    let i = type_open(doc, close)?;
    if i > 0 && matches!(doc.word(i - 1), "map" | "list" | "set" | "array") {
        return Some(i);
    }
    (i >= 3 && doc.word(i - 1) == ":" && doc.word(i - 2) == ":").then(|| i - 2)
}

// Also used in type positions, where generic records take plain brackets.
#[cfg(not(rv_scanner))]
fn type_open(doc: &Document, close: usize) -> Option<usize> {
    if doc.word(close) != ">" {
        return None;
    }
    let mut depth = 1;
    for i in (0..close).rev() {
        match doc.word(i) {
            ">" if i > 0 && doc.word(i - 1) == "-" => (),
            ">" => depth += 1,
            "<" => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            ";" | "{" | "}" | "=" => break,
            _ => (),
        }
    }
    None
}

// Locate the callee, positional index and first token of the current
// argument. Signature help and parameter navigation share the same walk.
#[cfg(rv_scanner)]
fn call_site(doc: &Document, end: usize) -> Option<(usize, usize, usize)> {
    let (callee, arg, first) = scanner::rv_editor_call_site(
        end as u64,
        |i| doc.word(i as usize).to_owned(),
        |i| doc.callback_headers.get(&(i as usize)).map(|&open| open as u64),
    )?;
    Some((callee as usize, arg as usize, first as usize))
}

#[cfg(not(rv_scanner))]
fn call_site(doc: &Document, end: usize) -> Option<(usize, usize, usize)> {
    let mut depth = 0usize;
    let mut arg = 0;
    let mut first = None;
    let mut i = end;
    while i > 0 {
        i -= 1;
        if let Some(&open) = doc.callback_headers.get(&i) {
            i = open;
            continue;
        }
        match doc.word(i) {
            ">" if depth == 0 && matches!(doc.word(i + 1), "(" | "[") => {
                if let Some(open) = type_arguments_start(doc, i) { i = open; }
            }
            "]" | "}" | ")" => depth += 1,
            "[" | "{" | "(" if depth != 0 => depth -= 1,
            "," if depth == 0 => {
                first.get_or_insert(i + 1);
                arg += 1;
            }
            ";" | "{" | "[" if depth == 0 => break,
            "(" if depth == 0 && i > 0 => {
                let start = type_arguments_start(doc, i - 1).unwrap_or(i);
                return Some((start.checked_sub(1)?, arg, first.unwrap_or(i + 1)));
            }
            _ => (),
        }
    }
    None
}

#[cfg(rv_scanner)]
fn label_at(doc: &Document, i: usize) -> bool {
    scanner::rv_editor_label(i as u64, false, |i| doc.word(i as usize).to_owned())
}

#[cfg(not(rv_scanner))]
fn label_at(doc: &Document, i: usize) -> bool {
    i > 0 && matches!(doc.word(i - 1), "(" | ",")
        && doc.word(i + 1) == ":" && doc.word(i + 2) != ":"
}

#[cfg(rv_scanner)]
pub(super) fn reference_key(index: &Index, doc: &Document, i: usize) -> Option<Key> {
    scanner::rv_editor_reference_target(i as u64, label_at(doc, i),
        || call_site(doc, i).map(|(callee, _, _)| callee as u64),
        |pos| index.resolve(doc, pos as usize),
        |key| {
            let (source, owner) = index.find(&key)?;
            let row = scanner::rv_editor_named_reference(
                owner.kind as u64, owner.index as u64, owner.limit as u64, source.definitions.len() as u64,
                |j| source.definitions[j as usize].index as u64,
                |j| source.definitions[j as usize].name == doc.word(i),
            )?;
            Some(source.definitions[row as usize].key.clone())
        },
    )
}

#[cfg(not(rv_scanner))]
pub(super) fn reference_key(index: &Index, doc: &Document, i: usize) -> Option<Key> {
    if label_at(doc, i) {
        if let Some((callee, _, _)) = call_site(doc, i) {
            let key = index.resolve(doc, callee)?;
            let (source, owner) = index.find(&key)?;
            if !matches!(owner.kind, 6 | 12) { return None; }
            let body = owner.limit;
            return source.definitions.iter()
                .find(|d| d.index > owner.index && d.index < body && d.name == doc.word(i))
                .map(|d| d.key.clone());
        }
    }
    index.resolve(doc, i)
}

fn signature(doc: &Document, index: &Index, api: &Catalog, offset: usize) -> String {
    let end = doc.starts.partition_point(|&o| o < offset);
    let Some((callee, arg, first)) = call_site(doc, end) else { return "null".into() };
    let Some(key) = index.resolve(doc, callee) else { return "null".into() };
    let (label, params, docs) = if let Some((_, d)) = index.find(&key) {
        (&d.detail, &d.params, &d.docs)
    } else if let Key::v_Api(name) = key {
        let Some(item) = api.entries.get(&name) else {
            return "null".into();
        };
        (&item.signature, &item.params, api.summary(&name, item))
    } else {
        return "null".into();
    };
    #[cfg(rv_scanner)]
    {
        scanner::rv_editor_signature(
            label.clone(), scanner::RvList::new(params.clone()), docs.clone(), arg as u64,
            label_at(doc, first).then(|| doc.word(first).to_owned()),
        )
    }
    #[cfg(not(rv_scanner))]
    {
        let arg = if label_at(doc, first) {
            params.iter().position(|p| {
                p.split('=').next().and_then(|p| p.split_whitespace().last()) == Some(doc.word(first))
            }).unwrap_or(arg)
        } else {
            arg
        };
        let items = array(params.iter().map(|p| format!("{{\"label\":{}}}", quote(p))));
        let active = arg.min(params.len().saturating_sub(1));
        format!("{{\"activeSignature\":0,\"activeParameter\":{active},\"signatures\":[{{\"label\":{},\"documentation\":{},\"parameters\":{items}}}]}}",quote(label),quote(docs))
    }
}

pub(super) fn references(index: &Index, doc: &Document, key: &Key, declare: bool) -> Vec<usize> {
    #[cfg(rv_scanner)]
    let spelling = scanner::rv_editor_reference_spelling(
        key.clone(), doc.uri.clone(), |i| doc.word(i as usize).to_owned(),
        || index.find(key).map(|(_, d)| d.name.clone()),
    );
    #[cfg(not(rv_scanner))]
    let spelling = match key {
        Key::v_Item(_, name)
        | Key::v_Method(_, _, name)
        | Key::v_Field(_, _, name)
        | Key::v_Variant(_, _, name) => Some(name.as_str()),
        Key::v_Api(name) => name.rsplit('.').next(),
        Key::v_Binding(uri, i) if uri == &doc.uri => Some(doc.word(*i as usize)),
        Key::v_Binding(..) => index.find(key).map(|(_, d)| d.name.as_str()),
        Key::v_Module(_) => None,
    };
    #[cfg(rv_scanner)]
    {
        scanner::rv_editor_references(
            doc.names.len() as u64,
            declare,
            |i| spelling.as_deref().is_none_or(|name| name == doc.word(i as usize)),
            |i| doc.definitions.iter().any(|d| d.index == i as usize),
            |i| reference_key(index, doc, i as usize).as_ref() == Some(key),
        ).into_vec().into_iter().map(|i| i as usize).collect()
    }
    #[cfg(not(rv_scanner))]
    {
        let mut found = vec![];
        for i in 0..doc.names.len() {
            if spelling.is_some_and(|s| s != doc.word(i)) {
                continue;
            }
            if !declare && doc.definitions.iter().any(|d| d.index == i) {
                continue;
            }
            if reference_key(index, doc, i).as_ref() == Some(key) {
                found.push(i);
            }
        }
        found
    }
}

#[cfg(rv_scanner)]
pub(super) fn actions(
    buffer: &super::Open,
    params: &Value,
    published: BTreeSet<String>,
) -> Result<String> {
    let (bounds, reports) = scanner::rv_editor_action_candidates(
        params.clone(), usize::MAX as u64, scanner::RvList::new(published.into_iter().collect()),
    )?;
    if reports.as_slice().is_empty() {
        return Ok("[]".into());
    }
    let mut doc = Document::new(buffer.uri.clone(), buffer.text.clone());
    let symbols = if bounds {
        super::super::symbols::source_symbols(&mut doc.names)
    } else {
        vec![]
    };
    let edit = |(title, edit): (String, super::fixes::Edit)| {
        let range = doc.lines.range(&doc.text, edit.span.start, edit.span.end);
        (title, range, edit.text)
    };
    Ok(scanner::rv_editor_actions(
        doc.uri.clone(), reports, doc.starts.len() as u64,
        |line, col| {
            let pos = Position { line: line as usize, character: col as usize };
            doc.lines.offset(&doc.text, pos) as u64
        },
        |i| doc.starts[i as usize] as u64,
        |i| doc.end(i as usize) as u64,
        |i, message| super::fixes::bound(&doc, &symbols, i as usize, &message).map(edit),
        |i, item| super::fixes::semicolon(&doc, i as usize, &item).map(edit),
        |i, message| super::fixes::suggestion(&doc, i as usize, &message).map(edit),
    ))
}

#[cfg(not(rv_scanner))]
// Match core fields, since editors may drop the code and related notes.
// Use the server's message and ranges for edits, never client-supplied text.
fn diagnostic_key(item: &Value) -> Option<(&str, usize, usize, usize, usize)> {
    if item.field("source").ok()?.text().ok()? != "RustV" {
        return None;
    }
    let range = item.field("range").ok()?;
    let start = Position::read(range.field("start").ok()?).ok()?;
    let end = Position::read(range.field("end").ok()?).ok()?;
    let message = item.field("message").ok()?.text().ok()?;
    Some((
        message,
        start.line,
        start.character,
        end.line,
        end.character,
    ))
}

#[cfg(not(rv_scanner))]
pub(super) fn actions(
    buffer: &super::Open,
    params: &Value,
    published: BTreeSet<String>,
) -> Result<String> {
    let context = params.field("context")?;
    if let Some(only) = context.optional("only")? {
        if !only
            .list()?
            .iter()
            .any(|kind| kind.text().is_ok_and(|s| s == "quickfix" || s.is_empty()))
        {
            return Ok("[]".into());
        }
    }
    let requested: BTreeSet<_> = context
        .field("diagnostics")?
        .list()?
        .iter()
        .filter_map(diagnostic_key)
        .collect();
    if published.is_empty() || requested.is_empty() {
        return Ok("[]".into());
    }
    let mut doc = Document::new(buffer.uri.clone(), buffer.text.clone());
    let symbols = if requested.iter().any(|d| d.0.starts_with("declare `")) {
        super::super::symbols::source_symbols(&mut doc.names)
    } else {
        vec![]
    };
    let fixes: BTreeSet<_> = published
        .iter()
        .filter_map(|report| {
            let item = super::json::parse(report.as_bytes()).ok()?;
            if !requested.contains(&diagnostic_key(&item)?) {
                return None;
            }
            quick_fix(&doc, &symbols, &item)
        })
        .collect();
    Ok(array(fixes.into_iter()))
}

// Only offer edits for a compiler hint that still matches the exact token.
// Keep the user's module alias when correcting a qualified operation.
#[cfg(not(rv_scanner))]
fn quick_fix(
    doc: &Document,
    symbols: &[super::super::symbols::Symbol],
    d: &Value,
) -> Option<String> {
    let string = |key| d.field(key).ok()?.text().ok();
    if string("source")? != "RustV" {
        return None;
    }
    let range = d.field("range").ok()?;
    let byte = |key| {
        Some(
            doc.lines
                .offset(&doc.text, Position::read(range.field(key).ok()?).ok()?),
        )
    };
    let start = byte("start")?;
    let end = byte("end")?;
    // A bound failure can point at an operator, including a shift.
    let i = doc.starts.binary_search(&start).ok()?;
    if end != doc.end(i) {
        return None;
    }
    let message = string("message")?;
    let preferred = string("code") != Some("E0277");
    let (title, edit) = if !preferred {
        super::fixes::bound(doc, symbols, i, message)?
    } else if string("code") == Some("E0308") {
        super::fixes::semicolon(doc, i, d)?
    } else {
        super::fixes::suggestion(doc, i, message)?
    };
    let range = doc.lines.range(&doc.text, edit.span.start, edit.span.end);
    let text = edit.text;
    let edit = format!(r#"{{"range":{range},"newText":{}}}"#, quote(&text));
    let changes = format!(r#"{{{}:[{edit}]}}"#, quote(&doc.uri));
    Some(format!(
        r#"{{"title":{},"kind":"quickfix","isPreferred":{preferred},"edit":{{"changes":{changes}}}}}"#,
        quote(&title)
    ))
}

// Use the same overlay, imports and bindings as hover. Only resolve
// complete tokens that could name a public catalog entry. In particular,
// avoid trying to infer the receiver of every arbitrary method call.
fn sdk_references(params: &Value, doc: &Document, index: &Index, api: &Catalog) -> Result<String> {
    #[cfg(rv_scanner)]
    let (start, end) = {
        let range = scanner::rv_editor_hint_range(params.clone(), usize::MAX as u64, |line, col| {
            let pos = Position { line: line as usize, character: col as usize };
            doc.lines.offset(&doc.text, pos) as u64
        })?;
        let (start, end) = range.unwrap_or_default();
        (start as usize, end as usize)
    };
    #[cfg(not(rv_scanner))]
    let (start, end) = {
        let range = params.field("range")?;
        let offset = |name| -> Result<usize> {
            Ok(doc.lines.offset(&doc.text, Position::read(range.field(name)?)?))
        };
        (offset("start")?, offset("end")?)
    };
    if end.saturating_sub(start) > 65536 {
        return Err("select up to 64 KiB for an SDK lookup".into());
    }
    let first = doc.starts.partition_point(|&at| at < start);
    let last = doc.starts.partition_point(|&at| at < end);
    let candidate = |i: usize| -> Option<String> {
        let word = doc.word(i);
        let name = if i >= 2 && doc.word(i - 1) == "." {
            let (local, module) = doc.imports.get(doc.word(i - 2))?;
            if *local { return None; }
            let name = format!("{module}.{word}");
            if !api.entries.contains_key(&name) && !api.types.contains_key(&name) { return None; }
            name
        } else {
            if doc.word(i + 1) != "(" || !api.entries.contains_key(word) { return None; }
            word.to_owned()
        };
        (doc.end(i) <= end).then_some(name)
    };
    let resolved = |i, name: &str| matches!(reference_key(index, doc, i), Some(Key::v_Api(key)) if key == name);
    #[cfg(rv_scanner)]
    return Ok(scanner::rv_editor_sdk_references(first as u64, last.max(first) as u64,
        |i| candidate(i as usize), |i| doc.word(i as usize).to_owned(),
        |i, name| resolved(i as usize, &name)));
    #[cfg(not(rv_scanner))]
    {
        let mut names = Vec::new();
        let mut more = false;
        for i in first..last {
            let Some(name) = candidate(i) else { continue; };
            if i > 0 && matches!(doc.word(i - 1), "let" | "for") { continue; }
            if names.contains(&name) || !resolved(i, &name) { continue; }
            if names.len() == 8 { more = true; break; }
            names.push(name);
        }
        let names = array(names.iter().map(|name| quote(name)));
        Ok(format!(r#"{{"names":{names},"more":{more}}}"#))
    }
}

#[cfg(rv_scanner)]
pub(super) fn request(
    method: scanner::rv_EditorFeature,
    params: &Value,
    doc: &Document,
    index: &Index,
    api: &Catalog,
    hints: &mut super::hints::Hints,
) -> Result<String> {
    use scanner::{rv_EditorDocument as Whole, rv_EditorPlan as Plan};
    let plan = scanner::rv_editor_plan(method, params.clone(), usize::MAX as u64,
        |line, col| {
            let pos = Position { line: line as usize, character: col as usize };
            doc.lines.offset(&doc.text, pos) as u64
        },
        |offset| {
            let i = doc.token(offset as usize)?;
            Some((i as u64, reference_key(index, doc, i)?))
        },
    )?;
    match plan {
        Plan::v_Document(Whole::v_SdkReferences) => sdk_references(params, doc, index, api),
        Plan::v_Document(Whole::v_Inlay) => hints.inlay(index, doc, params),
        Plan::v_Document(Whole::v_Format) => {
            let after = super::super::format::format(&doc.text)?;
            Ok(scanner::rv_editor_format(after != doc.text, after, || {
                doc.lines.range(&doc.text, 0, doc.text.len())
            }))
        }
        Plan::v_Document(Whole::v_Symbols) => Ok(scanner::rv_editor_document_symbols(
            doc.definitions.len() as u64,
            |i| {
                let d = &doc.definitions[i as usize];
                (d.index as u64, d.kind as u64)
            },
            |i| {
                let d = &doc.definitions[i as usize];
                (d.name.clone(), d.detail.clone(), doc.range(d.index))
            },
        )),
        Plan::v_Complete(at) => Ok(complete(doc, index, api, at as usize)),
        Plan::v_Signature(at) => Ok(signature(doc, index, api, at as usize)),
        Plan::v_Missing => Ok("null".into()),
        Plan::v_Prepare(i, key) => Ok(super::rename::prepare(index, doc, i as usize, &key)),
        Plan::v_Rename(i, key, name) => super::rename::rename(index, doc, i as usize, &key, &name),
        Plan::v_Highlight(key) => {
            let hits = references(index, doc, &key, true).into_iter().map(|i| i as u64).collect();
            Ok(scanner::rv_editor_highlights(scanner::RvList::new(hits), |i| doc.range(i as usize)))
        }
        Plan::v_Definition(key) => {
            Ok(index.find(&key).map_or_else(|| "null".into(), |(file, d)| file.location(d.index)))
        }
        Plan::v_References(key, declare) => Ok(array(index.files.values().flat_map(|d| {
            references(index, d, &key, declare).into_iter().map(|i| d.location(i))
        }))),
        Plan::v_Hover(i, key) => {
            let i = i as usize;
            let detail = if let Some((file, d)) = index.find(&key) {
                Some(scanner::rv_editor_hover_local(
                    d.kind as u64, d.detail.clone(), d.docs.clone(),
                    || hints.lookup(index, file, d.index).map(str::to_owned),
                ))
            } else if let Key::v_Api(name) = key {
                let ty = api.type_detail(&name);
                let item = api.entries.get(&name);
                let slot = ty.is_some() && item.is_some() && i >= 2 && library_type_slot(doc, i - 2);
                scanner::rv_editor_hover_api(
                    ty, slot,
                    item.map(|e| (e.signature.clone(), api.summary(&name, e).clone(), e.browser)),
                    || api.fields.get(&name).map(|fields| scanner::RvList::new(fields.iter()
                        .map(|(label, ty)| (label.clone(), ty.clone())).collect())),
                    || if item.is_none() || slot {
                        let warning = api.warning(&name);
                        (!warning.is_empty()).then(|| warning.to_owned())
                    } else {
                        super::super::capabilities::describe(&name)
                    },
                )
            } else {
                None
            };
            Ok(scanner::rv_editor_hover(detail, || doc.range(i)))
        }
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn request(
    method: &str,
    params: &Value,
    doc: &Document,
    index: &Index,
    api: &Catalog,
    hints: &mut super::hints::Hints,
) -> Result<String> {
    if method == "rustv/sdkReferences" {
        return sdk_references(params, doc, index, api);
    }
    if method == "textDocument/inlayHint" {
        return hints.inlay(index, doc, params);
    }
    if method == "textDocument/formatting" {
        let after = super::super::format::format(&doc.text)?;
        {
            if after == doc.text {
                return Ok("[]".into());
            }
            return Ok(format!(
                "[{{\"range\":{},\"newText\":{}}}]",
                doc.lines.range(&doc.text, 0, doc.text.len()),
                quote(&after)
            ));
        }
    }
    if method == "textDocument/documentSymbol" {
        let mut symbols = doc
            .definitions
            .iter()
            .filter(|s| s.kind != 13)
            .collect::<Vec<_>>();
        symbols.sort_by_key(|s| s.index);
        return Ok(array(symbols.into_iter().map(|d|{
            let range=doc.range(d.index);
            format!("{{\"name\":{},\"kind\":{},\"detail\":{},\"range\":{range},\"selectionRange\":{range}}}",quote(&d.name),d.kind,quote(&d.detail))
        })));
    }
    let offset = doc
        .lines
        .offset(&doc.text, Position::read(params.field("position")?)?);
    if method == "textDocument/completion" {
        return Ok(complete(doc, index, api, offset));
    }
    if method == "textDocument/signatureHelp" {
        return Ok(signature(doc, index, api, offset));
    }
    let Some(i) = doc.token(offset) else {
        return Ok("null".into());
    };
    let Some(key) = reference_key(index, doc, i) else {
        return Ok("null".into());
    };
    let definition = index.find(&key);
    match method {
        "textDocument/prepareRename" => Ok(super::rename::prepare(index, doc, i, &key)),
        "textDocument/rename" => {
            super::rename::rename(index, doc, i, &key, params.field("newName")?.text()?)
        }
        "textDocument/documentHighlight" => Ok(array(
            references(index, doc, &key, true)
                .into_iter()
                .map(|i| format!(r#"{{"range":{}}}"#, doc.range(i))),
        )),
        "textDocument/definition" => {
            Ok(definition.map_or("null".into(), |(file, d)| file.location(d.index)))
        }
        "textDocument/references" => {
            let declare = matches!(
                params
                    .field("context")
                    .and_then(|c| c.field("includeDeclaration")),
                Ok(super::json::Bool(true))
            );
            Ok(array(index.files.values().flat_map(|d| {
                references(index, d, &key, declare)
                    .into_iter()
                    .map(|i| d.location(i))
            })))
        }
        "textDocument/hover" => {
            let text = if let Some((file, d)) = definition {
                if d.kind == 13 {
                    hints.lookup(index, file, d.index)
                        .map(|ty| format!("{}: {ty}", d.detail))
                        .unwrap_or_else(|| d.detail.clone())
                } else {
                    let mut detail = d.detail.clone();
                    if !d.docs.is_empty() {
                        detail.push_str("\n\n");
                        detail.push_str(&d.docs);
                    }
                    if d.detail.starts_with("host fn ") {
                        detail.push_str("\n\nCompile the host to verify this implementation.");
                    }
                    detail
                }
            } else if let Key::v_Api(name) = key {
                if let Some(ty) = api.type_detail(&name).filter(|_| {
                    !api.entries.contains_key(&name) || i >= 2 && library_type_slot(doc, i - 2)
                }) {
                    let mut detail = ty;
                    if let Some(fields) = api.fields.get(&name) {
                        detail.push('\n');
                        for (field, ty) in fields {
                            detail.push_str(&format!("\n{ty} {field}"));
                        }
                    }
                    let note = api.warning(&name);
                    if !note.is_empty() { detail.push_str("\n\n"); detail.push_str(note); }
                    detail
                } else {
                    let Some(item) = api.entries.get(&name) else {
                        return Ok("null".into());
                    };
                    let mut text = item.signature.clone();
                    if let Some(targets) = super::super::capabilities::describe(&name) {
                        text.push_str("\n\n");
                        text.push_str(&targets);
                    }
                    let summary = api.summary(&name, item);
                    if !summary.is_empty() {
                        text.push_str("\n\n");
                        text.push_str(summary);
                    }
                    if let Some(supported) = item.browser {
                        text.push_str(if supported {
                            "\n\nPlayground supported"
                        } else {
                            "\n\nOutside the playground"
                        });
                    }
                    text
                }
            } else {
                return Ok("null".into());
            };
            Ok(format!(
                "{{\"range\":{},\"contents\":{{\"kind\":\"plaintext\",\"value\":{}}}}}",
                doc.range(i),
                quote(&text)
            ))
        }
        _ => Err("unsupported language feature".into()),
    }
}
