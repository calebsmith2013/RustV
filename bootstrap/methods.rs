// SPDX-License-Identifier: GPL-3.0-only
//! The receiver chooses the method. An implementation can precede the type
//! declaration and callers can precede both, even across separate files.
use super::{signatures, spelling, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Default)]
pub(super) struct Methods {
    types: BTreeMap<String, String>,
    traits: BTreeSet<String>,
    aliases: HashMap<String, String>,
    outputs: HashMap<String, String>,
    fields: HashMap<String, HashMap<String, String>>,
    owners: BTreeMap<String, BTreeSet<String>>,
    public: BTreeSet<String>,
    definitions: BTreeSet<String>,
}

pub(super) fn key(owner: &str, name: &str) -> String {
    format!("@{owner}.{name}")
}

pub(super) fn receiver_name(ty: &str) -> &str {
    ty.trim_start_matches("rv_").split('<').next().unwrap_or("")
}

impl Methods {
    pub fn declared(&self, name: &str) -> bool {
        self.types.contains_key(name)
    }

    pub fn known(&self, name: &str) -> bool {
        self.declared(self.expand(name)) || self.traits.contains(name)
    }

    pub fn named(&self, name: &str) -> bool {
        self.owners.contains_key(name)
    }

    pub fn trait_name(&mut self, name: &str) {
        self.traits.insert(name.to_owned());
    }

    pub fn enabled(&self) -> bool {
        !self.owners.is_empty()
    }

    pub fn record(&mut self, item: &[String], namespace: &str) {
        let owner = &item[1];
        self.types.insert(owner.clone(), namespace.into());
        self.outputs.insert(owner.clone(), owner.clone());
        if let Some(open) = item.iter().position(|t| t == "(") {
            let mut members = HashMap::new();
            for field in signatures::parameters(item, open, item.len().saturating_sub(1)) {
                members.insert(item[field.name].clone(), item[field.start].clone());
            }
            self.fields.insert(owner.clone(), members);
        }
    }

    pub fn alias(&mut self, item: &[String]) {
        if let Some(i) = item.iter().position(|t| t == "=") {
            if let Some(target) = item.get(i + 1) {
                self.aliases.insert(item[1].clone(), target.clone());
            }
        }
    }

    pub fn function(&mut self, item: &[String], owner: Option<&str>, public: bool) -> String {
        let name = &item[1];
        let output_key = if let Some(owner) = owner {
            let target = key(owner, name);
            self.owners.entry(name.clone()).or_default().insert(owner.to_owned());
            if public { self.public.insert(target.clone()); }
            target
        } else {
            name.clone()
        };
        let mut depth = 0usize;
        for (i, token) in item.iter().enumerate().skip(2) {
            match token.as_str() {
                "(" => depth += 1,
                ")" => depth = depth.saturating_sub(1),
                "-" if depth == 0 && item.get(i + 1).is_some_and(|t| t == ">") => {
                    if let Some(output) = item.get(i + 2) {
                        let result = if output == "Self" { owner.unwrap_or(output) } else { output };
                        self.outputs.insert(output_key.clone(), result.into());
                    }
                    break;
                }
                _ => (),
            }
        }
        if owner.is_none() { format!("rv_{name}") } else { output_key }
    }

    pub fn implementation(&self, name: &str, namespace: &str) -> Result<()> {
        match self.types.get(name) {
            None => Err(format!("impl needs a struct or enum declared in RustV, found {name}")),
            Some(module) if module != namespace => Err(format!("define methods in the same module as {name}")),
            _ => Ok(()),
        }
    }

    pub fn define(&mut self, owner: &str, name: &str) -> Result<()> {
        if !self.definitions.insert(key(owner, name)) {
            return Err(format!("duplicate method {owner}.{name}"));
        }
        Ok(())
    }

    // A known receiver disambiguates labels even if two methods of the
    // same name take different numbers of arguments. Never guess between
    // incompatible method signatures on an inferred value.
    pub fn resolve(
        &self, receiver: Option<&str>, name: &str, namespace: &str,
        equivalent: impl Fn(&str, &str) -> bool,
    ) -> Result<String> {
        let receiver = receiver.map(|ty| self.expand(ty))
            .filter(|ty| self.types.contains_key(*ty) || self.traits.contains(*ty));
        let owners = self.owners.get(name);
        let owner = if let Some(owner) = receiver {
            if !owners.is_some_and(|types| types.contains(owner)) {
                return Err(spelling::unknown("method", name, self.owners.iter()
                    .filter(|(_, types)| types.contains(owner)).map(|(n, _)| n.as_str())));
            }
            owner
        } else if let Some(owners) = owners {
            let mut concrete = owners.iter().filter(|ty| !self.traits.contains(*ty));
            let first = concrete.next().or_else(|| owners.first()).unwrap();
            let initial = key(first, name);
            for other in concrete {
                let other_key = key(other, name);
                if !equivalent(&initial, &other_key)
                    || !self.public.contains(&other_key) && self.types.get(other).is_some_and(|module|
                        !module.is_empty() && module != namespace)
                {
                    return Err(format!("cannot infer the receiver of {name}, give the value a type annotation"));
                }
            }
            first
        } else {
            return Err(spelling::unknown("method", name, self.owners.keys().map(String::as_str)));
        };
        let target = key(owner, name);
        if !self.public.contains(&target) && self.types.get(owner).is_some_and(|module| {
            !module.is_empty() && module != namespace
        }) {
            return Err(format!("{owner}.{name} is private\n  = add \x60pub\x60 to its declaration to share it"));
        }
        Ok(target)
    }

    fn expand<'a>(&'a self, mut name: &'a str) -> &'a str {
        for _ in 0..self.aliases.len() {
            let Some(next) = self.aliases.get(name) else { break };
            name = next;
        }
        name
    }

    // Resolve a chain of constructors, calls and projections. Bodies of
    // argument expressions are separate scopes and do not alter the owner.
    pub fn receiver(&self, words: &[String], bindings: &HashMap<String, String>) -> Option<String> {
        let first = words.first()?;
        let mut result = bindings.get(first).or_else(|| self.outputs.get(first))?;
        let mut depth = 0usize;
        let mut i = 1;
        while i < words.len() {
            match words[i].as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "." if depth == 0 => {
                    let field = words.get(i + 1)?;
                    let owner = self.expand(result);
                    result = if words.get(i + 2).is_some_and(|t| t == "(" || t == ":") {
                        self.outputs.get(&key(owner, field))?
                    } else {
                        self.fields.get(owner)?.get(field)?
                    };
                    i += 1;
                }
                _ => (),
            }
            i += 1;
        }
        Some(self.expand(result).to_owned())
    }
}
