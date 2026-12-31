// SPDX-License-Identifier: GPL-3.0-only
//! Recheck references to changed values, records, traits and implementations,
//! including uses inside interpolated text. Identical spellings across
//! namespaces may cause extra work, never an assumption about name binding.
use super::Snapshot;
#[cfg(not(rv_scanner))]
use std::collections::{BTreeMap, HashMap};

#[cfg(rv_scanner)]
use super::super::scanner::{rv_EditFile, rv_edit_reuse, RvList};

#[cfg(not(rv_scanner))]
fn dependent_bodies(callers: Vec<Vec<usize>>, mut changes: Vec<usize>) -> Vec<bool> {
    let mut affected = vec![false; callers.len()];
    while let Some(id) = changes.pop() {
        if id >= affected.len() {
            return vec![true; callers.len()];
        }
        if !affected[id] {
            affected[id] = true;
            changes.extend_from_slice(&callers[id]);
        }
    }
    affected
}

#[cfg(not(rv_scanner))]
fn definition_ranges(words: &[&str]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut depth = 0usize;
    let mut pos = 0;
    while pos < words.len() {
        let keyword = words[pos];
        match keyword {
            "{" => depth += 1,
            "}" => depth = depth.saturating_sub(1),
            "const" | "type" | "struct" | "trait" | "impl" if depth == 0 => {
                let prior = pos.checked_sub(1).map_or(";", |i| words[i]);
                let top = matches!(prior, ";" | "}" | "pub");
                let modifier = keyword == "struct"
                    && matches!(
                        prior,
                        "eq" | "ord" | "hash" | "copy" | "json" | "csv" | "sparse"
                    );
                if top || modifier {
                    let name = pos + 1;
                    let block = matches!(keyword, "trait" | "impl");
                    let mut end = name;
                    let mut nesting = 0usize;
                    while end < words.len() {
                        match (block, words[end]) {
                            (false, ";" | "{" | "}") => break,
                            (true, "{") => nesting += 1,
                            (true, "}") if nesting <= 1 => break,
                            (true, "}") => nesting -= 1,
                            _ => {}
                        }
                        end += 1;
                    }
                    if end >= name + 2 && (!block || nesting == 1)
                        && words.get(end) == Some(&if block { "}" } else { ";" })
                    {
                        ranges.push((name, end));
                        pos = end;
                    }
                }
            }
            _ => (),
        }
        pos += 1;
    }
    ranges
}

// Split only after a structural change. Keep the kind, visibility and
// delimiters of each definition in the surrounding structure.
#[cfg(not(rv_scanner))]
struct Definition<'a> {
    name: &'a str,
    words: &'a [&'a str],
    // Names made available implicitly, including callers of a default
    // method and reads of a field through an inferred receiver.
    members: Vec<&'a str>,
}

#[cfg(not(rv_scanner))]
impl<'a> Definition<'a> {
    fn read(words: &'a [&'a str]) -> Option<Self> {
        let mut name = *words.get(1)?;
        let mut members = Vec::new();
        if words[0] == "struct" {
            let record = words.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
            for field in super::super::signatures::record_names(&record) {
                let field = field.strip_prefix("p_")?;
                members.push(*words.iter().find(|s| **s == field)?);
            }
        } else if matches!(words[0], "impl" | "trait") {
            let open = words.iter().position(|&t| t == "{")?;
            if words[0] == "impl" {
                let header = words[..open]
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect::<Vec<_>>();
                let first = super::super::generics::after(&header, 1);
                let owner = if let Some(index) = header.iter().position(|word| word == "for") {
                    members.push(*words.get(first)?);
                    index + 1
                } else {
                    first
                };
                name = *words.get(owner)?;
            }
            for pair in words[open..].windows(2) {
                if matches!(pair[0], "fn" | "type") && super::super::modules::ident(pair[1]) {
                    members.push(pair[1]);
                    if pair[1] == "iter" {
                        members.push("for");
                    }
                }
            }
        }
        super::super::modules::ident(name).then_some(Self {
            name,
            words,
            members,
        })
    }
}

#[cfg(not(rv_scanner))]
struct Definitions<'a> {
    other: Vec<&'a str>,
    items: Vec<Definition<'a>>,
}

#[cfg(not(rv_scanner))]
impl<'a> Definitions<'a> {
    fn read(words: &'a [&str]) -> Option<Self> {
        let mut other = Vec::new();
        let mut items = Vec::new();
        let mut first = 0;
        if words
            .iter()
            .any(|w| matches!(*w, "const" | "type" | "struct" | "trait" | "impl"))
        {
            for (name, end) in definition_ranges(words) {
                other.extend_from_slice(&words[first..name]);
                items.push(Definition::read(&words[name - 1..=end])?);
                first = end;
            }
        }
        other.extend_from_slice(&words[first..]);
        Some(Self { other, items })
    }
}

#[cfg(not(rv_scanner))]
struct Headers<'a> {
    // Retain non-function declarations, methods, imports and constants.
    structure: Vec<&'a str>,
    functions: BTreeMap<&'a str, (usize, &'a [String])>,
    methods: BTreeMap<(&'a str, &'a str), (usize, &'a [String])>,
}

#[cfg(not(rv_scanner))]
impl<'a> Headers<'a> {
    fn read(file: &'a Snapshot) -> Option<Self> {
        let words = &file.interface.words;
        let mut structure = Vec::new();
        let mut functions = BTreeMap::new();
        let mut methods = BTreeMap::new();
        let mut first = 0;
        for (i, head) in file.headers.iter().enumerate() {
            let name = words[head.name].as_str();
            let header = &words[head.start..head.open];
            if let Some(owner) = head.owner.as_deref() {
                if methods.insert((owner, name), (i, header)).is_some() {
                    return None;
                }
                continue;
            }
            structure.extend(words[first..head.start].iter().map(String::as_str));
            if functions.insert(name, (i, header)).is_some() {
                return None;
            }
            // The interface contains three tokens for a body, including
            // both braces and the elision marker between them.
            first = head.open + 3;
        }
        structure.extend(words[first..].iter().map(String::as_str));
        Some(Self {
            structure,
            functions,
            methods,
        })
    }
}

// Per snapshot, group each distinct identifier by the bodies that refer
// to it. The scanner has already expanded interpolations and removed
// comments. Literal text has no users, even in generated files.
#[cfg(not(rv_scanner))]
pub(super) type References = Vec<(Box<str>, Box<[usize]>)>;

// The RustV index is already part of the saved snapshot. Only lend
// the matching header slices, without copying defaults or parameters.
#[cfg(rv_scanner)]
pub(super) fn reuse(files: &[(&Snapshot, &Snapshot)]) -> Option<Vec<Vec<Option<usize>>>> {
    let snapshots = files.iter().map(|(a, b)| {
        rv_EditFile(a.index.p_api.clone(), b.index.p_api.clone(), b.index.p_users.clone())
    }).collect();
    let plans = rv_edit_reuse(RvList::new(snapshots), |file, old, new| {
        let (before, after) = files[file as usize];
        if old == new && std::ptr::eq(before, after) {
            return true;
        }
        let (a, b) = before.index.p_spans.element(old);
        let (c, d) = after.index.p_spans.element(new);
        before.interface.words[a as usize..b as usize] == after.interface.words[c as usize..d as usize]
    })?;
    Some(plans.elements().map(|row| {
        row.elements().map(|previous| previous.map(|i| i as usize)).collect()
    }).collect())
}

#[cfg(not(rv_scanner))]
pub(super) fn reuse(files: &[(&Snapshot, &Snapshot)]) -> Option<Vec<Vec<Option<usize>>>> {
    let mut structures = Vec::new();
    let mut indexes = Vec::new();
    let mut changed = Vec::new();
    let mut names = HashMap::new();
    for &(before, after) in files {
        let old = Headers::read(before)?;
        let new = Headers::read(after)?;
        structures.push((old.structure, new.structure));
        let mut previous = vec![None; after.bodies.len()];
        for (&key, &(index, header)) in &new.functions {
            match old.functions.get(key) {
                Some(&(prior, original)) if header == original => previous[index] = Some(prior),
                _ => changed.push(key),
            }
        }
        for &name in old.functions.keys() {
            if !new.functions.contains_key(name) {
                changed.push(name);
            }
        }
        for (key, (index, header)) in new.methods {
            if let Some(&(prior, original)) = old.methods.get(&key) {
                if original == header {
                    previous[index] = Some(prior);
                }
            }
        }
        indexes.push(previous);
        for file in [before, after] {
            for head in &file.headers {
                let next = names.len();
                names
                    .entry(file.interface.words[head.name].as_str())
                    .or_insert(next);
            }
        }
    }

    let mut definitions = Vec::new();
    let mut other = Vec::new();
    if structures.iter().any(|(before, after)| before != after) {
        // Unchanged files can forward a changed name through an alias or a
        // derived constant. Keep those edges, including across module imports.
        for (before, after) in &structures {
            let new = Definitions::read(after)?;
            if before != after {
                let old = Definitions::read(before)?;
                if old.other != new.other || old.items.len() != new.items.len() {
                    return None;
                }
                for (a, b) in old.items.iter().zip(&new.items) {
                    if a.name != b.name {
                        return None;
                    }
                    if a.words != b.words {
                        changed.push(b.name);
                    }
                }
                // A removed method or field still has callers in unchanged
                // source. Retain its edges through this comparison.
                definitions.extend(old.items);
            }
            other.extend(new.other);
            definitions.extend(new.items);
        }
        for item in &definitions {
            for name in std::iter::once(item.name).chain(item.members.iter().copied()) {
                let next = names.len();
                names.entry(name).or_insert(next);
            }
        }
    }

    let mut callers = vec![vec![]; names.len()];
    let mut connect = |caller: usize, id: usize| {
        if caller != id && callers[id].last() != Some(&caller) {
            callers[id].push(caller);
        }
    };
    for item in definitions {
        let owner = names[item.name];
        for &word in &item.words[1..] {
            if let Some(&id) = names.get(word) {
                connect(owner, id);
            }
        }
        for member in item.members {
            connect(names[member], owner);
        }
    }
    for &(_, file) in files {
        for (word, users) in &file.references {
            if let Some(&id) = names.get(word.as_ref()) {
                for &i in users.iter() {
                    let head = &file.headers[i];
                    connect(names[file.interface.words[head.name].as_str()], id);
                }
            }
        }
    }
    let affected = dependent_bodies(
        callers,
        changed.into_iter().map(|name| names[name]).collect(),
    );
    // A changed name in an unmodelled declaration or import still
    // requires checking all bodies. Never guess an edge across that gap.
    if other
        .iter()
        .any(|word| names.get(word).is_some_and(|&id| affected[id]))
    {
        return None;
    }
    for (row, &(_, file)) in indexes.iter_mut().zip(files) {
        for (old, head) in row.iter_mut().zip(&file.headers) {
            if affected[names[file.interface.words[head.name].as_str()]] {
                *old = None;
            }
        }
    }
    Some(indexes)
}
