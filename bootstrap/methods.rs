// SPDX-License-Identifier: GPL-3.0-only
//! The receiver chooses the method. An implementation can precede the type
//! declaration and callers can precede both, even across separate files.
use super::{signatures, spelling, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};

// When a later use of a closure fixes its input type, its original
// type parameter bounds still apply even after leaving that scope.
pub(super) struct ReceiverCheck<'a> {
    pub methods: &'a Methods,
    pub contracts: &'a super::constraints::Contracts,
    pub namespace: &'a str,
}

impl ReceiverCheck<'_> {
    pub fn resolve(
        &self, name: &str, ty: &str, parameter: Option<&str>, bounds: &[String],
    ) -> Result<String> {
        let owner = match parameter {
            Some(param) => self.contracts.receiver_from(param, name, Some(bounds))?,
            None if self.methods.known(ty) => ty,
            None => return Err(format!("unknown method {name} on `{ty}`")),
        };
        self.methods.resolve(Some(owner), name, self.namespace, Lookup::Method, |_, _| false)
    }
}

pub(super) enum Lookup {
    Associated,
    Method,
    // Only borrow a shared argument layout. The actual receiver must
    // pass method lookup with its own visibility and trait bounds later.
    Layout,
}

#[cfg(not(rv_scanner))]
pub(super) struct Candidate {
    pub matches: bool,
    pub associated: bool,
    pub contract: bool,
    pub visible: bool,
    pub equivalent: bool,
}

#[cfg(not(rv_scanner))]
pub(super) enum Choice {
    Use(usize),
    Hidden(usize),
    WrongReceiver(usize),
    Ambiguous,
    Missing,
}

#[cfg(not(rv_scanner))]
fn select_method(known: bool, associated: bool, choices: Vec<Candidate>) -> Choice {
    if known {
        return match choices.iter().position(|item| item.matches) {
            Some(i) if !choices[i].visible => Choice::Hidden(i),
            Some(i) if choices[i].associated != associated => Choice::WrongReceiver(i),
            Some(i) => Choice::Use(i),
            None => Choice::Missing,
        };
    }
    let mut concrete = choices.iter().enumerate().filter(|(_, item)| !item.contract && !item.associated);
    let Some((first, item)) = concrete.next() else {
        return choices.iter().position(|item| item.contract && !item.associated)
            .map_or(Choice::Missing, Choice::Use);
    };
    if concrete.any(|(_, other)| !other.visible || !other.equivalent) {
        Choice::Ambiguous
    } else if !item.visible {
        Choice::Hidden(first)
    } else {
        Choice::Use(first)
    }
}

#[derive(Default)]
pub(super) struct Methods {
    types: BTreeMap<String, String>,
    traits: BTreeSet<String>,
    implementations: Vec<(String, String)>,
    inherited: BTreeMap<String, String>,
    ambiguous: BTreeSet<String>,
    aliases: HashMap<String, String>,
    outputs: HashMap<String, String>,
    fields: HashMap<String, HashMap<String, String>>,
    owners: BTreeMap<String, BTreeSet<String>>,
    associated: BTreeSet<String>,
    public: BTreeSet<String>,
    definitions: BTreeSet<String>,
}

#[cfg(rv_scanner)]
pub(super) fn key(owner: &str, name: &str) -> String {
    super::scanner::rv_method_key(owner.into(), name.into())
}

#[cfg(not(rv_scanner))]
pub(super) fn key(owner: &str, name: &str) -> String {
    format!("@{owner}.{name}")
}

#[cfg(not(rv_scanner))]
pub(super) fn receiver_name(ty: &str) -> &str {
    ty.trim_start_matches("rv_").split('<').next().unwrap_or("")
}

impl Methods {
    pub fn declared(&self, name: &str) -> bool {
        self.types.contains_key(name)
    }

    pub fn known(&self, name: &str) -> bool {
        self.declared(&self.expand(name)) || self.traits.contains(name)
    }

    pub fn named(&self, name: &str) -> bool {
        self.owners.contains_key(name)
    }

    pub fn trait_name(&mut self, name: &str) {
        self.traits.insert(name.to_owned());
    }

    pub fn implements(&mut self, owner: &str, contract: &str) {
        self.implementations.push((owner.into(), contract.into()));
    }

    // Keep one signature per trait method. A default is visible on the
    // implementing type without copying its body into every implementation.
    // Link after all files have supplied their headers, including overrides.
    pub fn link_defaults(&mut self, contracts: &super::constraints::Contracts) {
        for (owner, contract) in &self.implementations {
            let Some(members) = contracts.members.get(contract) else { continue };
            for member in members.iter().filter(|m| m.defaulted) {
                let name = &member.name;
                let target = key(owner, name);
                let inherited = key(contract, name);
                let owners = self.owners.entry(name.clone()).or_default();
                #[cfg(rv_scanner)]
                {
                    use super::scanner::{rv_default_method, rv_DefaultMethod as Default};
                    let action = rv_default_method(
                        owner.clone(), contract.clone(), inherited.clone(), owners.insert(owner.clone()),
                        self.inherited.get(&target).cloned(), contracts.exported.contains(contract),
                        self.outputs.get(&inherited).cloned(),
                    );
                    match action {
                        Default::v_Keep => (),
                        Default::v_Conflict => { self.ambiguous.insert(target); }
                        Default::v_Supply(public, output) => {
                            if public { self.public.insert(target.clone()); }
                            if let Some(ty) = output { self.outputs.insert(target.clone(), ty); }
                            self.inherited.insert(target, inherited);
                        }
                    }
                }
                #[cfg(not(rv_scanner))]
                {
                    if !owners.insert(owner.clone()) {
                        if self.inherited.get(&target).is_some_and(|old| *old != inherited) {
                            self.ambiguous.insert(target);
                        }
                        continue;
                    }
                    if contracts.exported.contains(contract) { self.public.insert(target.clone()); }
                    if let Some(output) = self.outputs.get(&inherited) {
                        let ty = if output == contract { owner } else { output };
                        self.outputs.insert(target.clone(), ty.clone());
                    }
                    self.inherited.insert(target, inherited);
                }
            }
        }
    }

    fn signature(&self, owner: &str, name: &str) -> String {
        let target = key(owner, name);
        self.inherited.get(&target).cloned().unwrap_or(target)
    }

    pub fn enabled(&self) -> bool {
        !self.owners.is_empty()
    }

    pub fn record(&mut self, item: &[String], namespace: &str) {
        let owner = &item[1];
        self.types.insert(owner.clone(), namespace.into());
        self.outputs.insert(owner.clone(), owner.clone());
        let open = super::generics::after(item, 2);
        if item.get(open).is_some_and(|t| t == "(") {
            let mut members = HashMap::new();
            for field in signatures::parameters(item, open, item.len().saturating_sub(1)) {
                members.insert(item[field.name].clone(), item[field.start].clone());
            }
            self.fields.insert(owner.clone(), members);
        }
    }

    #[cfg(rv_scanner)]
    pub fn alias(&mut self, item: &[String]) {
        let target = super::scanner::rv_declared_receiver(
            item.len() as u64, |i| item[i as usize].clone(), true, None,
        );
        if let Some(target) = target {
            self.aliases.insert(item[1].clone(), target);
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn alias(&mut self, item: &[String]) {
        if let Some(i) = item.iter().position(|t| t == "=") {
            if let Some(target) = item.get(i + 1) {
                self.aliases.insert(item[1].clone(), target.clone());
            }
        }
    }

    #[cfg(rv_scanner)]
    pub fn function(&mut self, item: &[String], owner: Option<&str>, public: bool, associated: bool) -> String {
        let header = super::scanner::rv_method_header(
            item.len() as u64, |i| item[i as usize].clone(), owner.map(str::to_owned), public, associated,
        );
        if let Some(owner) = owner {
            self.owners.entry(item[1].clone()).or_default().insert(owner.to_owned());
        }
        if header.p_exported { self.public.insert(header.p_key.clone()); }
        if header.p_associated { self.associated.insert(header.p_key.clone()); }
        if let Some(output) = header.p_output { self.outputs.insert(header.p_key, output); }
        header.p_symbol
    }

    #[cfg(not(rv_scanner))]
    pub fn function(&mut self, item: &[String], owner: Option<&str>, public: bool, associated: bool) -> String {
        let name = &item[1];
        let output_key = if let Some(owner) = owner {
            let target = key(owner, name);
            self.owners.entry(name.clone()).or_default().insert(owner.to_owned());
            if public { self.public.insert(target.clone()); }
            if associated { self.associated.insert(target.clone()); }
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

    #[cfg(rv_scanner)]
    pub fn implementation(&self, name: &str, namespace: &str) -> Result<()> {
        super::scanner::rv_check_impl_owner(name.into(), namespace.into(), self.types.get(name).cloned())
    }

    #[cfg(not(rv_scanner))]
    pub fn implementation(&self, name: &str, namespace: &str) -> Result<()> {
        match self.types.get(name) {
            None => Err(format!("impl needs a struct or enum declared in RustV, found {name}")),
            Some(module) if module != namespace => Err(format!("define methods in the same module as {name}")),
            _ => Ok(()),
        }
    }

    #[cfg(rv_scanner)]
    pub fn define(&mut self, owner: &str, name: &str) -> Result<()> {
        super::scanner::rv_define_method(owner.into(), name.into(), |key| self.definitions.insert(key))
    }

    #[cfg(not(rv_scanner))]
    pub fn define(&mut self, owner: &str, name: &str) -> Result<()> {
        if !self.definitions.insert(key(owner, name)) {
            return Err(format!("duplicate method {owner}.{name}"));
        }
        Ok(())
    }

    // A known receiver disambiguates labels even if two methods of the
    // same name take different numbers of arguments. Never guess between
    // incompatible method signatures on an inferred value.
    #[cfg(rv_scanner)]
    pub fn resolve(
        &self, receiver: Option<&str>, name: &str, namespace: &str, lookup: Lookup,
        equivalent: impl Fn(&str, &str) -> bool,
    ) -> Result<String> {
        use super::scanner::{rv_resolve_method, rv_MethodOwner, RvList};
        let associated = matches!(lookup, Lookup::Associated);
        let receiver = receiver.map(|ty| self.expand(ty)).filter(|ty| self.known(ty));
        let owners: Vec<_> = self.owners.get(name).into_iter().flatten().collect();
        let candidates = owners.iter().map(|&owner| {
            let target = key(owner, name);
            rv_MethodOwner {
                p_name: owner.clone(), p_associated: self.associated.contains(&target),
                p_contract: self.traits.contains(owner), p_exported: self.public.contains(&target),
                p_namespace: self.types.get(owner).cloned().unwrap_or_default(),
                p_ambiguous: self.ambiguous.contains(&target),
            }
        }).collect();
        let signature = |i: u64| self.signature(owners[i as usize], name);
        rv_resolve_method(
            receiver.clone(), name.into(), namespace.into(), associated, matches!(lookup, Lookup::Layout),
            RvList::new(candidates), |a, b| equivalent(&signature(a), &signature(b)), signature,
            |kind| {
                let names = self.owners.iter().filter(|(n, types)| {
                    types.iter().any(|ty| receiver.as_ref().is_none_or(|r| r == ty)
                        && self.associated.contains(&key(ty, n)) == associated)
                }).map(|(n, _)| n.as_str());
                spelling::unknown(&kind, name, names)
            },
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn resolve(
        &self, receiver: Option<&str>, name: &str, namespace: &str, lookup: Lookup,
        equivalent: impl Fn(&str, &str) -> bool,
    ) -> Result<String> {
        let associated = matches!(lookup, Lookup::Associated);
        let provisional = matches!(lookup, Lookup::Layout);
        let receiver = receiver.map(|ty| self.expand(ty)).filter(|ty| self.known(ty));
        let owners: Vec<_> = self.owners.get(name).into_iter().flatten().collect();
        let mut initial: Option<String> = None;
        let choices = owners.iter().map(|&owner| {
            let target = key(owner, name);
            let contract = !provisional && self.traits.contains(owner);
            let associated = self.associated.contains(&target);
            let visible = provisional || self.public.contains(&target)
                || self.types.get(owner).is_none_or(|ns| ns.is_empty() || ns == namespace);
            let equivalent = if receiver.is_some() || contract || associated {
                true
            } else if let Some(first) = &initial {
                equivalent(first, &self.signature(owner, name))
            } else {
                initial = Some(self.signature(owner, name));
                true
            };
            Candidate { matches: receiver == Some(owner.as_str()), contract, associated, visible, equivalent }
        }).collect();
        match select_method(receiver.is_some(), associated, choices) {
            Choice::Use(i) if !provisional && self.ambiguous.contains(&key(owners[i], name)) =>
                Err(format!("ambiguous method {name} on {}, provided by multiple traits", owners[i])),
            Choice::Use(i) => Ok(self.signature(owners[i], name)),
            Choice::Hidden(i) => Err(format!("{}.{name} is private\n  = add `pub` to its declaration to share it", owners[i])),
            Choice::WrongReceiver(i) if associated => Err(format!("method {}.{name} needs a value as its receiver", owners[i])),
            Choice::WrongReceiver(i) => Err(format!("{name} is an associated function\n  = call `{}.{name}` on the type", owners[i])),
            Choice::Ambiguous => Err(format!("cannot infer the receiver of {name}, give the value a type annotation")),
            Choice::Missing => {
                let kind = if associated { "associated function" } else { "method" };
                let names = self.owners.iter().filter(|(n, types)| {
                    types.iter().any(|ty| receiver.is_none_or(|r| r == ty)
                        && self.associated.contains(&key(ty, n)) == associated)
                }).map(|(n, _)| n.as_str());
                Err(spelling::unknown(kind, name, names))
            }
        }
    }

    #[cfg(rv_scanner)]
    fn expand(&self, name: &str) -> String {
        super::scanner::rv_expand_receiver(name.into(), self.aliases.len() as u64, |key| self.aliases.get(&key).cloned())
    }

    #[cfg(not(rv_scanner))]
    fn expand<'a>(&'a self, mut name: &'a str) -> &'a str {
        for _ in 0..self.aliases.len() {
            let Some(next) = self.aliases.get(name) else { break };
            name = next;
        }
        name
    }

    // Resolve a chain of constructors, calls and projections. Bodies of
    // argument expressions are separate scopes and do not alter the owner.
    #[cfg(rv_scanner)]
    pub fn receiver(&self, words: &[String], bindings: &HashMap<String, String>) -> Option<String> {
        super::scanner::rv_receiver_path(
            words.len() as u64, |i| words[i as usize].clone(),
            |first| bindings.get(&first).or_else(|| self.outputs.get(&first)).cloned(),
            |ty| self.expand(&ty),
            |owner, field, method| {
                if method { self.outputs.get(&key(&owner, &field)).cloned() }
                else { self.fields.get(&owner)?.get(&field).cloned() }
            },
        )
    }

    #[cfg(not(rv_scanner))]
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
