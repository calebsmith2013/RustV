// SPDX-License-Identifier: GPL-3.0-only
//! Resolve nominal trait names before parsing generic declarations. RustV
//! checks method presence and argument labels before comparing the
//! substituted parameter and return types in semantic_types.rs.
use super::Result;
use std::collections::{BTreeMap, BTreeSet, HashMap};

// Keep reservation, spelling hints and editor completions in one order.
// The seed and RustV parsers check the actual operations independently.
pub(super) const BOUNDS: &[(&str, &str)] = &[
    ("eq", "Equality comparisons"),
    ("ord", "Total order and equality"),
    ("hash", "Hashing and equality for hash table keys"),
    ("add", "Addition and text concatenation"),
    ("number", "Arithmetic on integer and floating-point types"),
    ("integer", "Bit operations, total order and ranges on all integer widths"),
    ("signed", "Negation and arithmetic on signed integers and floats"),
    ("float", "Decimal precision and arithmetic on f32 and f64"),
    ("show", "Text interpolation"),
    ("csv", "Read and write typed records with use std csv"),
    ("json", "Read and write typed JSON with use std json"),
    ("send", "Owned values that can be shared with a native task"),
];

#[derive(Clone)]
pub(super) struct Requirement {
    pub name: String,
    pub labels: Vec<String>,
    pub defaulted: bool,
}

#[derive(Default)]
pub(super) struct Contracts {
    pub exported: BTreeSet<String>,
    pub arity: HashMap<String, usize>,
    pub parents: super::supertraits::Parents,
    pub members: BTreeMap<String, Vec<Requirement>>,
    defined: BTreeSet<String>,
    implementations: BTreeSet<(String, String)>,
    bounds: HashMap<String, Vec<String>>,
}

impl Contracts {
    // The parser stopped immediately after an unrecognized bound. Retain
    // its source position, and avoid suggesting impossible or repeated
    // constraints on either side of that name in the same parameter.
    #[cfg(rv_scanner)]
    pub fn bound_hint(
        &self,
        message: &mut String,
        words: &[String],
        at: usize,
        freestanding: bool,
        has_json: bool,
        has_csv: bool,
    ) {
        use super::scanner::{rv_bound_hint, RvList};
        message.push_str(&rv_bound_hint(
            words.len() as u64, at as u64, |i| words[i as usize].clone(),
            freestanding, has_json, has_csv,
            RvList::new(BOUNDS.iter().map(|&(name, _)| name.to_owned()).collect()),
            RvList::new(self.members.keys().cloned().collect()),
            |name| self.parents.get(&name).map(|(direct, _)| RvList::new(direct.to_vec())),
            |name| RvList::new(self.parents.guarantees(&name).map(str::to_owned).collect()),
        ));
    }

    #[cfg(not(rv_scanner))]
    pub fn bound_hint(
        &self,
        message: &mut String,
        words: &[String],
        at: usize,
        freestanding: bool,
        has_json: bool,
        has_csv: bool,
    ) {
        let Some(name) = words.get(at) else { return };
        let mut start = at;
        let mut end = at;
        while start >= 2 && words[start - 1] == "+" {
            start -= 2;
        }
        while end + 2 < words.len() && words[end + 1] == "+" {
            end += 2;
        }
        let owner = (start >= 3 && words[start - 3] == "trait" && words[start - 1] == ":")
            .then(|| words[start - 2].as_str());
        let direct = (start..=end)
            .step_by(2)
            .filter(|&i| i != at)
            .map(|i| words[i].as_str());
        let others: BTreeSet<_> = self.parents.walk(direct).collect();
        let builtins: Vec<_> = BOUNDS
            .iter()
            .map(|&(name, _)| name)
            .filter(|&name| (name != "show" || !freestanding) && (name != "json" || has_json))
            .filter(|&name| name != "csv" || has_csv)
            .filter(|candidate| {
                others
                    .iter()
                    .all(|bound| super::obligations::adds_bound(bound, candidate))
            })
            .collect();
        let traits = self
            .members
            .keys()
            .map(String::as_str)
            .filter(|&name| !others.contains(name))
            .filter(|&name| !self.parents.guarantees(name).any(|candidate| {
                others.iter().any(|current| super::obligations::conflicts_with(current, candidate))
            }))
            .filter(|&name| !owner.is_some_and(|ty| self.parents.walk([name]).any(|b| b == ty)));
        let candidates = builtins.iter().copied().chain(traits);
        if let Some(replacement) = super::spelling::closest(name, candidates) {
            message.push_str(&format!("\n  = did you mean `{replacement}`?"));
        } else if !builtins.is_empty() {
            message.push_str(&format!(
                ", expected {} or a declared trait",
                builtins.join(", ")
            ));
        }
    }

    pub fn clear(&mut self) {
        self.bounds.clear();
    }

    #[cfg(rv_scanner)]
    pub fn bind(&mut self, names: &[String], declarations: &[String]) {
        if self.members.is_empty() { return; }
        for (name, declaration) in names.iter().zip(declarations) {
            if let Some((owner, traits)) = super::scanner::rv_receiver_bounds(
                name.clone(), declaration.clone(), |ty| self.members.contains_key(&ty),
            ) {
                self.bounds.insert(owner, traits.into_vec());
            }
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn bind(&mut self, names: &[String], declarations: &[String]) {
        if self.members.is_empty() { return; }
        for (name, requirements) in names.iter().zip(declarations) {
            let traits: Vec<_> = requirements.split(" + ").filter_map(|bound| {
                bound.strip_prefix("rv_").map(|n| n.split('<').next().unwrap())
                    .filter(|n| self.members.contains_key(*n)).map(str::to_owned)
            }).collect();
            if !traits.is_empty() {
                self.bounds.insert(name.trim_start_matches("rv_").to_owned(), traits);
            }
        }
    }

    pub fn receiver<'a>(&'a self, name: &'a str, method: &str) -> Result<&'a str> {
        self.receiver_from(name, method, self.bounds.get(name).map(Vec::as_slice))
    }

    #[cfg(rv_scanner)]
    pub fn receiver_from<'a>(
        &'a self, name: &'a str, method: &str, generic: Option<&'a [String]>,
    ) -> Result<&'a str> {
        use super::scanner::{rv_trait_receiver, RvList};
        let selected = rv_trait_receiver(
            name.to_owned(), method.to_owned(),
            generic.map(|names| RvList::new(names.to_vec())), !self.parents.empty(),
            |ty| self.parents.get(&ty).map(|(direct, _)| RvList::new(direct.to_vec())),
            |ty| self.members.get(&ty).is_some_and(|items| items.iter().any(|m| m.name == method)),
        )?;
        Ok(match selected {
            Some(key) => self.members.get_key_value(&key).unwrap().0.as_str(),
            None => name,
        })
    }

    #[cfg(not(rv_scanner))]
    pub fn receiver_from<'a>(
        &'a self, name: &'a str, method: &str, generic: Option<&'a [String]>,
    ) -> Result<&'a str> {
        if generic.is_none() && self.parents.get(name).is_none() { return Ok(name); }
        let roots = generic.into_iter().flatten().map(String::as_str)
            .chain(generic.is_none().then_some(name));
        let mut matches = self.parents.walk(roots).filter(|&ty| {
            self.members.get(ty).is_some_and(|items| items.iter().any(|m| m.name == method))
        });
        let Some(first) = matches.next() else {
            if generic.is_none() { return Ok(name); }
            return Err(format!("no bound on {name} provides method {method}"));
        };
        if let Some(second) = matches.next() {
            return Err(format!("ambiguous method {method} on {name}, available from both {first} and {second}"));
        }
        Ok(first)
    }

    #[cfg(rv_scanner)]
    pub fn define(&mut self, name: &str) -> Result<()> {
        super::scanner::rv_trait_definition(
            name.to_owned(), self.defined.insert(name.to_owned()),
            super::scanner::RvList::new(BOUNDS.iter().map(|&(key, _)| key.to_owned()).collect()),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn define(&mut self, name: &str) -> Result<()> {
        if !self.defined.insert(name.to_owned()) {
            return Err(format!("duplicate trait {name}"));
        }
        if name == "Self" || BOUNDS.iter().any(|&(bound, _)| name == bound) {
            return Err(format!("reserved trait name {name}"));
        }
        Ok(())
    }

    #[cfg(rv_scanner)]
    pub fn implement(&mut self, name: &str, owner: &str) -> Result<()> {
        super::scanner::rv_trait_implementation(
            name.to_owned(), owner.to_owned(), self.members.contains_key(name),
            || super::scanner::RvList::new(self.members.keys().cloned().collect()),
            || self.implementations.insert((name.to_owned(), owner.to_owned())),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn implement(&mut self, name: &str, owner: &str) -> Result<()> {
        if !self.members.contains_key(name) {
            return Err(super::spelling::unknown("trait", name, self.members.keys().map(String::as_str)));
        }
        if !self.implementations.insert((name.to_owned(), owner.to_owned())) {
            return Err(format!("duplicate implementation of {name} for {owner}"));
        }
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    pub fn check(&self, name: &str, provided: &[Requirement]) -> Option<(usize, String)> {
        let required = &self.members[name];
        for (i, member) in provided.iter().enumerate() {
            let method = &member.name;
            let Some(want) = required.iter().find(|r| r.name == *method) else {
                return Some((i, format!("method {method} is not part of trait {name}")));
            };
            if want.labels.len() != member.labels.len() {
                let args = super::declarations::arguments(want.labels.len());
                return Some((i, format!("method {name}.{method} expects {args}")));
            }
            for (j, label) in want.labels.iter().enumerate() {
                if *label != member.labels[j] {
                    return Some((i, format!("method {name}.{method} needs parameter {label} at position {}", j + 1)));
                }
            }
        }
        required.iter().find(|m| !m.defaulted && !provided.iter().any(|p| p.name == m.name)).map(|r| {
            (provided.len(), format!("missing method {} for trait {name}", r.name))
        })
    }
}
