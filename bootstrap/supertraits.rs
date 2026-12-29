// SPDX-License-Identifier: GPL-3.0-only
//! Collect direct supertraits before checking bodies or implementations.
//! Share the resulting graph between method resolution and type checking.
use super::constraints::BOUNDS;
use super::inference::Definition;
use std::collections::BTreeMap;
#[cfg(not(rv_scanner))]
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Clone)]
struct Entry {
    direct: Vec<String>,
    site: Definition,
    mask: u64,
}

#[derive(Clone, Default)]
pub(super) struct Parents(Rc<BTreeMap<String, Entry>>);

// Only the compiler's fixed set of built-in bounds uses bits. User-defined
// traits have no count limit and keep their ordinary declaration names.
const _: () = assert!(BOUNDS.len() <= u64::BITS as usize);

fn bit(name: &str) -> u64 {
    BOUNDS
        .iter()
        .position(|&(n, _)| name == n)
        .map_or(0, |i| 1 << i)
}

#[cfg(not(rv_scanner))]
fn incompatible(mask: u64) -> bool {
    mask & bit("float") != 0 && mask & (bit("integer") | bit("ord") | bit("hash")) != 0
}

fn builtins(mask: u64) -> impl Iterator<Item = &'static str> {
    BOUNDS
        .iter()
        .enumerate()
        .filter_map(move |(i, &(name, _))| (mask & (1 << i) != 0).then_some(name))
}

#[cfg(not(rv_scanner))]
fn inherited_bounds(parents: Vec<Vec<usize>>, mut masks: Vec<u64>) -> (Vec<u64>, Vec<usize>) {
    let mut children = vec![vec![]; parents.len()];
    let mut missing: Vec<_> = parents.iter().map(Vec::len).collect();
    let mut ready = Vec::new();
    for (index, dependencies) in parents.iter().enumerate() {
        if dependencies.is_empty() {
            ready.push(index);
        }
        for &parent in dependencies {
            children[parent].push(index);
        }
    }
    while let Some(parent) = ready.pop() {
        for &child in &children[parent] {
            masks[child] |= masks[parent];
            missing[child] -= 1;
            if missing[child] == 0 {
                ready.push(child);
            }
        }
    }
    if missing.iter().all(|&n| n == 0) {
        return (masks, vec![]);
    }
    let count = parents.len();
    let edges = parents
        .into_iter()
        .enumerate()
        .flat_map(|(i, parents)| parents.into_iter().map(move |parent| (i, parent)))
        .collect();
    (
        vec![],
        super::semantic_types::layout::dependency_cycle(count, edges),
    )
}

impl Parents {
    pub fn discover(&mut self, header: &[String], file: usize, offset: usize) {
        let start = super::generics::after(header, 2);
        if header.get(start).is_none_or(|word| word != ":") {
            return;
        }
        // Ordinary bound parsing diagnoses incomplete and unknown names.
        let direct: Vec<_> = super::obligations::bounds(&header[start..])
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        let site = Definition {
            file,
            offset,
            kind: "trait",
        };
        let mask = direct.iter().fold(0, |mask, name| mask | bit(name));
        Rc::make_mut(&mut self.0).insert(header[1].clone(), Entry { direct, site, mask });
    }

    pub fn get(&self, name: &str) -> Option<(&[String], Definition)> {
        self.0.get(name).map(|e| (e.direct.as_slice(), e.site))
    }

    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }

    fn mask(&self, name: &str) -> u64 {
        self.0
            .get(name)
            .map_or_else(|| bit(name), |entry| entry.mask)
    }

    #[cfg(not(rv_scanner))]
    pub fn excludes(&self, current: &str, required: &str) -> bool {
        incompatible(self.mask(current) | self.mask(required))
    }

    pub fn guarantees(&self, bound: &str) -> impl Iterator<Item = &'static str> {
        builtins(self.0.get(bound).map_or(0, |e| e.mask))
    }

    // Visit each ancestor only once, even if the same method arrives
    // through both sides of a diamond. Preserve source order for diagnostics.
    #[cfg(not(rv_scanner))]
    pub fn walk<'a>(
        &'a self,
        roots: impl IntoIterator<Item = &'a str>,
    ) -> impl Iterator<Item = &'a str> {
        let mut roots = roots.into_iter();
        let mut pending = Vec::new();
        let mut seen = HashSet::new();
        std::iter::from_fn(move || loop {
            let name = pending.pop().or_else(|| roots.next())?;
            if !self.empty() {
                if !seen.insert(name) {
                    continue;
                }
                if let Some(entry) = self.0.get(name) {
                    pending.extend(entry.direct.iter().rev().map(String::as_str));
                }
            }
            return Some(name);
        })
    }

    // A generic parameter can combine unrelated traits that hide
    // incompatible numeric guarantees. Check one parameter at a time.
    #[cfg(rv_scanner)]
    pub fn conflict(&self, header: &[String]) -> Option<(usize, usize)> {
        if self.empty() { return None; }
        super::scanner::rv_trait_conflict(
            super::generics::read_header(header).p_bounds,
            |at| self.mask(&header[at as usize]), |name| bit(&name),
        ).map(|(slot, at)| (slot as usize, at as usize))
    }

    #[cfg(not(rv_scanner))]
    pub fn conflict(&self, header: &[String]) -> Option<(usize, usize)> {
        if self.empty() {
            return None;
        }
        let mut previous = 0;
        let mut mask = 0;
        for (slot, at, name) in super::generics::bounds(header) {
            if previous != slot {
                previous = slot;
                mask = 0;
            }
            mask |= self.mask(name);
            if incompatible(mask) { return Some((slot, at)); }
        }
        None
    }

    #[cfg(rv_scanner)]
    pub fn link(&mut self) -> Option<(Definition, String)> {
        if self.empty() { return None; }
        use super::scanner::{rv_link_traits, rv_TraitEdges, RvList};
        let rows = self.0.iter().map(|(name, entry)| rv_TraitEdges {
            p_name: name.clone(), p_direct: RvList::new(entry.direct.clone()), p_mask: entry.mask,
        }).collect();
        let (masks, index, error) = rv_link_traits(RvList::new(rows), |name| bit(&name));
        for (entry, mask) in Rc::make_mut(&mut self.0).values_mut().zip(masks.into_vec()) {
            entry.mask = mask;
        }
        (!error.is_empty()).then(|| (self.0.values().nth(index as usize).unwrap().site, error))
    }

    #[cfg(not(rv_scanner))]
    pub fn link(&mut self) -> Option<(Definition, String)> {
        if self.empty() {
            return None;
        }
        let names: Vec<_> = self.0.keys().map(String::as_str).collect();
        let index: BTreeMap<_, _> = names
            .iter()
            .enumerate()
            .map(|(i, &name)| (name, i))
            .collect();
        let parents = self
            .0
            .values()
            .map(|entry| {
                entry
                    .direct
                    .iter()
                    .filter_map(|name| index.get(name.as_str()).copied())
                    .collect()
            })
            .collect();
        let masks = self.0.values().map(|entry| entry.mask).collect();
        let (masks, cycle) = inherited_bounds(parents, masks);
        if let Some(&first) = cycle.first() {
            let path = cycle
                .iter()
                .map(|&i| names[i])
                .collect::<Vec<_>>()
                .join(" -> ");
            return Some((
                self.0[names[first]].site,
                format!("trait inheritance cycle: {path}"),
            ));
        }
        for ((name, entry), mask) in Rc::make_mut(&mut self.0).iter_mut().zip(masks) {
            if incompatible(mask) {
                return Some((
                    entry.site,
                    format!("float cannot be combined with integer, ord or hash for {name}"),
                ));
            }
            entry.mask = mask;
        }
        None
    }
}
