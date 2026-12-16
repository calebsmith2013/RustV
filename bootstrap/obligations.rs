// SPDX-License-Identifier: GPL-3.0-only
//! Generic requirements are attached to the same fresh slots as the call.
//! Evaluate them after inference, independently of declaration order.
use super::inference::{root, Id, Term, UNKNOWN};
use std::collections::{HashMap, HashSet};

// Unlike a fresh call slot, a declaration parameter cannot be bound to
// a concrete value. Keep its source name and the assumptions in scope.
pub(super) struct Parameter {
    pub name: String,
    pub bounds: Vec<String>,
}

pub(super) enum Proof {
    Implied,
    Conflict,
    Missing,
}

#[cfg(rv_scanner)]
use super::scanner::bound_proof;

#[cfg(not(rv_scanner))]
fn bound_proof(bound: &str, needed: &str) -> Proof {
    let numeric = matches!(bound, "number" | "integer" | "signed" | "float");
    if bound == needed || numeric && matches!(needed, "number" | "add")
        || bound == "hash" && needed == "eq"
        || bound == "integer" && matches!(needed, "ord" | "hash")
        || bound == "float" && needed == "signed"
        || (bound == "ord" || numeric) && matches!(needed, "eq" | "<=")
    {
        Proof::Implied
    } else if bound == "float" && matches!(needed, "integer" | "ord" | "hash")
        || needed == "float" && matches!(bound, "integer" | "ord" | "hash")
    {
        Proof::Conflict
    } else {
        Proof::Missing
    }
}

pub(super) fn adds_bound(bound: &str, candidate: &str) -> bool {
    matches!(bound_proof(bound, candidate), Proof::Missing)
}

pub(super) fn conflicts_with(bound: &str, candidate: &str) -> bool {
    matches!(bound_proof(bound, candidate), Proof::Conflict)
}

impl Parameter {
    pub fn problem(&self, needed: &str) -> Option<String> {
        #[cfg(rv_scanner)]
        { super::scanner::parameter_problem(&self.name, &self.bounds, needed) }
        #[cfg(not(rv_scanner))]
        {
            for bound in &self.bounds {
                match bound_proof(bound, needed) {
                    Proof::Implied => return None,
                    Proof::Conflict => {
                        return Some(format!("the `{bound}` bound on {} excludes `{needed}`", self.name));
                    }
                    Proof::Missing => {}
                }
            }
            let required = if needed == "<=" { "ord" } else { needed };
            if self.name.contains("::") {
                return Some(format!("associated type {} requires `{required}` on its trait declaration", self.name));
            }
            if self.name == "Self" {
                return Some(format!("default method requires `Self: {required}`, which the trait does not guarantee"));
            }
            let mut all: Vec<_> = self.bounds.iter().map(String::as_str)
                .filter(|bound| !matches!(bound_proof(required, bound), Proof::Implied))
                .collect();
            all.push(required);
            Some(format!("declare `{}: {}` in the type parameters", self.name, all.join(" + ")))
        }
    }
}

pub(super) enum Rule {
    Accept,
    Elements,
    Reject(String),
}

#[cfg(rv_scanner)]
use super::scanner::bound_rule;

#[cfg(not(rv_scanner))]
fn bound_rule(name: &str, bound: &str, declared: bool, implemented: bool) -> Rule {
    let numeric = matches!(name, "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "f32" | "f64");
    let composite = matches!(name, "option" | "result" | "tuple" | "box" | "array" | "list" | "set");
    let problem = match bound {
        "integer" if !matches!(name, "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32") => "the `integer` bound requires an integer type",
        "signed" if !matches!(name, "i8" | "i16" | "i32" | "i64" | "f32" | "f64") => "the `signed` bound requires a signed integer or float",
        "float" if !matches!(name, "f32" | "f64") => "the `float` bound requires f32 or f64",
        "number" if !numeric => "the `number` bound requires an integer or float",
        "add" if !numeric && name != "text" => "the `add` bound requires text or numbers",
        "show" if !numeric && !matches!(name, "bool" | "text") => {
            "interpolation requires text, a number or bool"
        }
        "integer" | "signed" | "float" | "number" | "add" | "show" | "send" => return Rule::Accept,
        "<=" | "ord" if composite || implemented => return Rule::Elements,
        "<=" if declared || matches!(name, "map" | "fn" | "iter.Iter") => {
            "ordered comparison requires a type with an ordering"
        }
        "<=" => return Rule::Accept,
        "hash" if composite || name == "map" || implemented => return Rule::Elements,
        "ord" | "hash"
            if matches!(
                name,
                "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "bool" | "unit" | "text" | "bytes" | "path"
            ) =>
        {
            return Rule::Accept
        }
        "hash" => "the `hash` bound requires a hashable type",
        "ord" => "expected a totally ordered type",
        "eq" | "json" if composite || name == "map" || implemented => return Rule::Elements,
        "eq" | "json" if !declared && !matches!(name, "fn" | "iter.Iter") => return Rule::Accept,
        "eq" => "the `eq` bound requires a comparable type",
        "json" => "expected a JSON-compatible type",
        _ if implemented => return Rule::Accept,
        _ => "the trait bound",
    };
    Rule::Reject(problem.into())
}

// A header has already been split from its parameters. Leave malformed
// declarations for the parser and never treat a bound as a fresh variable.
pub(super) fn bounds(header: &[String]) -> Vec<(usize, String)> {
    super::generics::bounds(header).map(|(slot, _, bound)| (slot, bound.to_owned())).collect()
}

#[derive(Default)]
pub(super) struct Rules {
    pub parents: super::supertraits::Parents,
    declarations: HashMap<String, HashMap<String, Vec<(usize, String)>>>,
}

impl Rules {
    pub fn parameter_problem(&self, parameter: &Parameter, bound: &str) -> Option<String> {
        if self.parents.empty() {
            return parameter.problem(bound);
        }
        let custom = bound != "<=" && !super::constraints::BOUNDS.iter().any(|&(name, _)| name == bound);
        if custom {
            if self.parents.walk(parameter.bounds.iter().map(String::as_str)).any(|name| name == bound) {
                return None;
            }
        } else if parameter.bounds.iter().flat_map(|name| self.parents.guarantees(name))
            .any(|parent| matches!(bound_proof(parent, bound), Proof::Implied))
        {
            return None;
        }
        // Report the bounds that the caller wrote. An impossible pair of
        // inherited requirements must never become a proposed source edit.
        let problem = parameter.problem(bound)?;
        for current in &parameter.bounds {
            if self.parents.excludes(current, bound) {
                return Some(format!("the `{current}` bound on {} excludes `{bound}`", parameter.name));
            }
        }
        if parameter.name != "Self" && self.parents.get(bound).is_some() && !parameter.bounds.is_empty() {
            let ancestors: HashSet<_> = self.parents.walk([bound]).collect();
            let mut shorter = Parameter { name: parameter.name.clone(), bounds: vec![] };
            for current in &parameter.bounds {
                if !ancestors.contains(current.as_str()) && !self.parents.guarantees(bound).any(|parent|
                    matches!(bound_proof(parent, current), Proof::Implied)
                ) {
                    shorter.bounds.push(current.clone());
                }
            }
            return shorter.problem(bound);
        }
        Some(problem)
    }

    pub fn declared(&self, name: &str) -> bool {
        self.declarations.contains_key(name)
    }

    pub fn declare(&mut self, name: &str, modifier: &str) {
        let facts = self.declarations.entry(name.into()).or_default();
        match modifier {
            "eq" | "copy" | "ord" | "hash" => {
                facts.entry("eq".into()).or_default();
                if modifier == "hash" { facts.entry("hash".into()).or_default(); }
                if modifier == "ord" {
                    facts.entry("ord".into()).or_default();
                    facts.entry("<=".into()).or_default();
                }
            }
            "csv" | "json" => {
                facts.entry("json".into()).or_default();
            }
            _ => {}
        }
    }

    // An implementation can introduce extra requirements, with parameters
    // in a different order than the type declaration. Map by name.
    pub fn implement(&mut self, header: &[String], target: &[String], name: &str) {
        let names = super::generics::names(header);
        let mut conditions = vec![];
        // Only plain parameter arguments have a direct slot. Specializations
        // with nested patterns also receive the backend's structural check.
        for (index, condition) in bounds(header) {
            let Some(parameter) = names.get(index) else {
                continue;
            };
            let mut depth = 0usize;
            let mut slot = 0;
            for token in &target[1..] {
                match token.as_str() {
                    "<" | "(" => depth += 1,
                    ">" | ")" => depth = depth.saturating_sub(1),
                    "," if depth == 1 => slot += 1,
                    _ if depth == 1 && token == *parameter => {
                        conditions.push((slot, condition.clone()))
                    }
                    _ => (),
                }
            }
        }
        self.declarations
            .entry(target[0].clone())
            .or_default()
            .insert(name.into(), conditions);
    }

    pub fn failure<'a>(
        &'a self,
        terms: &[Term],
        links: &[Id],
        parameters: &HashMap<Id, Parameter>,
        id: Id,
        bound: &'a str,
    ) -> Option<(Id, &'a str, String)> {
        let mut pending = vec![(id, bound)];
        let mut seen = HashSet::new();
        while let Some((next, bound)) = pending.pop() {
            let id = root(links, next);
            if id == UNKNOWN || !seen.insert((id, bound)) {
                continue;
            }
            let term = &terms[id as usize];
            if term.name == "?" {
                continue;
            }
            if let Some(parameter) = parameters.get(&id) {
                if let Some(problem) = self.parameter_problem(parameter, bound) {
                    return Some((id, bound, problem));
                }
                continue;
            }
            let facts = self.declarations.get(term.name.as_ref());
            let conditions = facts.and_then(|set| set.get(bound));
            let library = super::semantic_types::comparison_bound(&term.name, bound);
            let declared = facts.is_some() || library.is_some();
            let implemented = conditions.is_some() || library == Some(true);
            match bound_rule(&term.name, bound, declared, implemented) {
                Rule::Accept => {
                    for (slot, constraint) in conditions.into_iter().flatten().rev() {
                        if let Some(arg) = term.args.get(*slot) {
                            pending.push((*arg, constraint));
                        }
                    }
                }
                Rule::Elements if term.name == "array" => pending.push((term.args[0], bound)),
                Rule::Elements => pending.extend(term.args.iter().rev().map(|&arg| (arg, bound))),
                Rule::Reject(reason) => return Some((id, bound, reason)),
            }
        }
        None
    }
}
