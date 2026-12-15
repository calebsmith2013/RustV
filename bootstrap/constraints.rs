// SPDX-License-Identifier: GPL-3.0-only
//! Resolve nominal trait names before parsing generic declarations. RustV
//! checks method presence and argument labels before comparing the
//! substituted parameter and return types in semantic_types.rs.
use super::Result;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone)]
pub(super) struct Requirement {
    pub name: String,
    pub labels: Vec<String>,
    pub defaulted: bool,
}

#[derive(Default)]
pub(super) struct Contracts {
    pub exported: BTreeSet<String>,
    pub members: BTreeMap<String, Vec<Requirement>>,
    defined: BTreeSet<String>,
    implementations: BTreeSet<(String, String)>,
    bounds: HashMap<String, Vec<String>>,
}

impl Contracts {
    pub fn clear(&mut self) {
        self.bounds.clear();
    }

    pub fn bind(&mut self, names: &[String], declarations: &[String]) {
        if self.members.is_empty() { return; }
        for (name, requirements) in names.iter().zip(declarations) {
            let traits: Vec<_> = requirements.split(" + ").filter_map(|bound| {
                bound.strip_prefix("rv_").filter(|n| self.members.contains_key(*n)).map(str::to_owned)
            }).collect();
            if !traits.is_empty() {
                self.bounds.insert(name.trim_start_matches("rv_").to_owned(), traits);
            }
        }
    }

    pub fn receiver<'a>(&'a self, name: &'a str, method: &str) -> Result<&'a str> {
        let Some(bounds) = self.bounds.get(name) else { return Ok(name) };
        let mut matches = bounds.iter().filter(|ty| self.members[*ty].iter().any(|m| m.name == method));
        let Some(first) = matches.next() else {
            return Err(format!("no bound on {name} provides method {method}"));
        };
        if let Some(second) = matches.next() {
            return Err(format!("ambiguous method {method} on {name}, available from both {first} and {second}"));
        }
        Ok(first)
    }

    pub fn define(&mut self, name: &str) -> Result<()> {
        if !self.defined.insert(name.to_owned()) {
            return Err(format!("duplicate trait {name}"));
        }
        if matches!(name, "add" | "number" | "integer" | "signed" | "float" | "ord" | "eq" | "send" | "show" | "json" | "Self") {
            return Err(format!("reserved trait name {name}"));
        }
        Ok(())
    }

    pub fn implement(&mut self, name: &str, owner: &str) -> Result<()> {
        if !self.members.contains_key(name) {
            return Err(super::spelling::unknown("trait", name, self.members.keys().map(String::as_str)));
        }
        if !self.implementations.insert((name.to_owned(), owner.to_owned())) {
            return Err(format!("duplicate implementation of {name} for {owner}"));
        }
        Ok(())
    }

    pub fn check(&self, name: &str, provided: &[Requirement]) -> Option<(usize, String)> {
        let required = &self.members[name];
        #[cfg(rv_scanner)]
        { super::scanner::check_contract(name, required, provided) }
        #[cfg(not(rv_scanner))]
        {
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
}
