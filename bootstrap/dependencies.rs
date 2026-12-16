// SPDX-License-Identifier: GPL-3.0-only
//! Recheck references to changed function interfaces, including stored
//! functions and uses inside interpolated text. Identical spellings across
//! namespaces may cause extra work, never an assumption about name binding.
use super::Snapshot;
use std::collections::BTreeMap;

#[cfg(rv_scanner)]
use super::super::scanner::dependent_bodies;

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
    let mut indexes = Vec::new();
    let mut changed = Vec::new();
    let mut names = BTreeMap::new();
    for &(before, after) in files {
        let old = Headers::read(before)?;
        let new = Headers::read(after)?;
        if old.structure != new.structure || old.methods.len() != new.methods.len() {
            return None;
        }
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

    let mut callers = vec![vec![]; names.len()];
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
                if let Some(&id) = names.get(word) {
                    if caller != id && callers[id].last() != Some(&caller) {
                        callers[id].push(caller);
                    }
                }
            }
        }
    }
    let affected = dependent_bodies(
        callers,
        changed.into_iter().map(|name| names[name]).collect(),
    );
    for (row, &(_, file)) in indexes.iter_mut().zip(files) {
        for (old, head) in row.iter_mut().zip(&file.headers) {
            if affected[names[file.interface.words[head.name].as_str()]] {
                *old = None;
            }
        }
    }
    Some(indexes)
}
