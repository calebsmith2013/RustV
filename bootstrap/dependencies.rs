// SPDX-License-Identifier: GPL-3.0-only
//! Recheck references to changed functions, constants and type aliases,
//! including uses inside interpolated text. Identical spellings across
//! namespaces may cause extra work, never an assumption about name binding.
use super::Snapshot;
use std::collections::BTreeMap;

#[cfg(rv_scanner)]
use super::super::scanner::{definition_ranges, dependent_bodies};

#[cfg(not(rv_scanner))]
fn dependent_bodies(callers: Vec<Vec<usize>>, mut changes: Vec<usize>) -> Vec<bool> {
    let mut affected = vec![false; callers.len()];
    while let Some(id) = changes.pop() {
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
        match words[pos] {
            "{" => depth += 1,
            "}" => depth = depth.saturating_sub(1),
            "const" | "type"
                if depth == 0 && (pos == 0 || matches!(words[pos - 1], ";" | "}" | "pub")) =>
            {
                let name = pos + 1;
                let mut end = name;
                while end < words.len() && !matches!(words[end], ";" | "{" | "}") {
                    end += 1;
                }
                if end >= name + 3 && words.get(end) == Some(&";") {
                    ranges.push((name, end));
                    pos = end;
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
struct Definitions<'a> {
    other: Vec<&'a str>,
    items: Vec<&'a [&'a str]>,
}

impl<'a> Definitions<'a> {
    fn read(words: &'a [&str]) -> Self {
        let mut other = Vec::new();
        let mut items = Vec::new();
        let mut first = 0;
        if words.iter().any(|w| matches!(*w, "const" | "type")) {
            for (name, end) in definition_ranges(words) {
                other.extend_from_slice(&words[first..name]);
                items.push(&words[name..end]);
                first = end;
            }
        }
        other.extend_from_slice(&words[first..]);
        Self { other, items }
    }
}

struct Headers<'a> {
    // Retain non-function declarations, methods, imports and constants.
    structure: Vec<&'a str>,
    functions: BTreeMap<&'a str, (usize, &'a [String])>,
    methods: Vec<usize>,
}

impl<'a> Headers<'a> {
    fn read(file: &'a Snapshot) -> Option<Self> {
        let words = &file.interface.words;
        let mut structure = Vec::new();
        let mut functions = BTreeMap::new();
        let mut methods = Vec::new();
        let mut first = 0;
        for (i, head) in file.headers.iter().enumerate() {
            if head.method {
                methods.push(i);
                continue;
            }
            structure.extend(words[first..head.start].iter().map(String::as_str));
            let name = words[head.name].as_str();
            let header = &words[head.start..head.open];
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

pub(super) fn reuse(files: &[(&Snapshot, &Snapshot)]) -> Option<Vec<Vec<Option<usize>>>> {
    let mut structures = Vec::new();
    let mut indexes = Vec::new();
    let mut changed = Vec::new();
    let mut names = BTreeMap::new();
    for &(before, after) in files {
        let old = Headers::read(before)?;
        let new = Headers::read(after)?;
        if old.methods.len() != new.methods.len() {
            return None;
        }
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
        for (i, j) in new.methods.into_iter().zip(old.methods) {
            previous[i] = Some(j);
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
            let new = Definitions::read(after);
            if before != after {
                let old = Definitions::read(before);
                if old.other != new.other || old.items.len() != new.items.len() {
                    return None;
                }
                for (a, b) in old.items.iter().zip(&new.items) {
                    if a[0] != b[0] {
                        return None;
                    }
                    if a != b {
                        changed.push(b[0]);
                    }
                }
            }
            other.extend(new.other);
            for item in new.items {
                let next = names.len();
                names.entry(item[0]).or_insert(next);
                definitions.push(item);
            }
        }
    }

    let mut callers = vec![vec![]; names.len()];
    let mut connect = |caller: usize, word: &str| {
        if let Some(&id) = names.get(word) {
            if caller != id && callers[id].last() != Some(&caller) {
                callers[id].push(caller);
            }
        }
    };
    for item in definitions {
        for &word in &item[1..] {
            connect(names[item[0]], word);
        }
    }
    for &(_, file) in files {
        for (body, head) in file.bodies.iter().zip(&file.headers) {
            let caller = names[file.interface.words[head.name].as_str()];
            let start = file.interface.starts[head.start];
            // Collect identifiers even in default expressions and strings.
            // RustV source identifiers are ASCII. Rechecking a name that
            // occurs in a comment or literal is safe.
            for word in
                file.text[start..body.end].split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            {
                connect(caller, word);
            }
        }
    }
    let affected = dependent_bodies(
        callers,
        changed.into_iter().map(|name| names[name]).collect(),
    );
    // Records, implementations and method signatures can expose a value
    // implicitly. Recheck the project when a changed name reaches one.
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
