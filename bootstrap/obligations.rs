// SPDX-License-Identifier: GPL-3.0-only
//! Generic requirements are attached to the same fresh slots as the call.
//! Evaluate them after inference, independently of declaration order.
use super::inference::{root, Id, Terms};
#[cfg(not(rv_scanner))]
use super::inference::UNKNOWN;
use std::collections::HashMap;
#[cfg(not(rv_scanner))]
use std::collections::HashSet;

// Unlike a fresh call slot, a declaration parameter cannot be bound to
// a concrete value. Keep its source name and the assumptions in scope.
pub(super) struct Parameter {
    pub name: String,
    pub bounds: Vec<String>,
}

#[cfg(not(rv_scanner))]
pub(super) enum Proof {
    Implied,
    Conflict,
    Missing,
}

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

#[cfg(not(rv_scanner))]
pub(super) fn adds_bound(bound: &str, candidate: &str) -> bool {
    matches!(bound_proof(bound, candidate), Proof::Missing)
}

#[cfg(not(rv_scanner))]
pub(super) fn conflicts_with(bound: &str, candidate: &str) -> bool {
    matches!(bound_proof(bound, candidate), Proof::Conflict)
}

#[cfg(not(rv_scanner))]
impl Parameter {
    pub fn problem(&self, needed: &str) -> Option<String> {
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

#[cfg(not(rv_scanner))]
pub(super) enum Rule {
    Accept,
    Elements,
    Reject(String),
}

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
        "send" if composite || declared || matches!(name, "map" | "task.Channel" | "task.Sender"
            | "task.Receiver" | "task.Group" | "task.Scope" | "task.Pool") => return Rule::Elements,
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
        "csv" if implemented => return Rule::Accept,
        "csv" => "expected a CSV-compatible record",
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
    #[cfg(rv_scanner)]
    pub fn parameter_problem(&self, parameter: &Parameter, bound: &str) -> Option<String> {
        use super::scanner::{rv_inherited_problem, RvList};
        let custom = bound != "<=" && !super::constraints::BOUNDS.iter().any(|&(name, _)| name == bound);
        let problem = rv_inherited_problem(
            parameter.name.clone(), RvList::new(parameter.bounds.clone()), bound.to_owned(),
            !self.parents.empty(), custom,
            |name| self.parents.get(&name).map(|(direct, _)| RvList::new(direct.to_vec())),
            |name| RvList::new(self.parents.guarantees(&name).map(str::to_owned).collect()),
        );
        (!problem.is_empty()).then_some(problem)
    }

    #[cfg(not(rv_scanner))]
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
        #[cfg(rv_scanner)]
        for bound in super::scanner::rv_declaration_bounds(modifier.to_owned()).into_vec() {
            facts.entry(bound).or_default();
        }
        #[cfg(not(rv_scanner))]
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
                if modifier == "csv" { facts.entry("csv".into()).or_default(); }
                facts.entry("json".into()).or_default();
            }
            _ => {}
        }
    }

    // Conditions use implementation parameter order. At a use, match
    // the complete target first, including nested and reordered parameters.
    pub fn implement(&mut self, header: &[String], target: &[String], name: &str) {
        self.declarations.entry(target[0].clone()).or_default()
            .insert(name.into(), bounds(header));
    }

    #[cfg(rv_scanner)]
    pub fn failure(
        &self, terms: &Terms, links: &[Id], parameters: &HashMap<Id, Parameter>,
        instances: &Instances, id: Id, bound: &str,
    ) -> Option<(Id, String, String)> {
        use super::scanner::{rv_bound_failure, rv_BoundFacts, RvList};
        rv_bound_failure(id, bound.to_owned(), |next| root(links, next),
            |id| {
                let term = terms.at(id);
                (term.name.to_owned(), RvList::new(term.args.to_vec()))
            },
            |id, bound| parameters.get(&id).map(|param| self.parameter_problem(param, &bound)),
            |name, bound| {
                let facts = self.declarations.get(&name);
                let conditions = facts.and_then(|set| set.get(&bound));
                let library = super::semantic_types::comparison_bound(&name, &bound);
                let pattern = conditions.and_then(|_| instances.get(&name)?.get(&bound));
                rv_BoundFacts {
                    p_declared: facts.is_some() || library.is_some(),
                    p_implemented: conditions.is_some() || library == Some(true),
                    p_conditions: RvList::new(conditions.into_iter().flatten()
                        .map(|(slot, key)| (*slot as u64, key.clone())).collect()),
                    p_pattern: pattern.map(|p| (p.target, RvList::new(p.variables.clone()))),
                }
            })
    }

    #[cfg(not(rv_scanner))]
    pub fn failure<'a>(
        &'a self,
        terms: &Terms,
        links: &[Id],
        parameters: &HashMap<Id, Parameter>,
        instances: &Instances,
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
            let term = terms.at(id);
            if term.name == "?" {
                continue;
            }
            if let Some(parameter) = parameters.get(&id) {
                if let Some(problem) = self.parameter_problem(parameter, bound) {
                    return Some((id, bound, problem));
                }
                continue;
            }
            let facts = self.declarations.get(term.name);
            let conditions = facts.and_then(|set| set.get(bound));
            let library = super::semantic_types::comparison_bound(term.name, bound);
            let declared = facts.is_some() || library.is_some();
            let implemented = conditions.is_some() || library == Some(true);
            match bound_rule(term.name, bound, declared, implemented) {
                Rule::Accept => {
                    let Some(conditions) = conditions else { continue };
                    let matched;
                    let slots = if let Some(pattern) = instances.get(term.name).and_then(|set| set.get(bound)) {
                        let Some(args) = pattern.bind(id, terms, links) else {
                            return Some((id, bound, "the trait bound".into()));
                        };
                        matched = args;
                        matched.as_slice()
                    } else {
                        term.args
                    };
                    for (slot, constraint) in conditions.iter().rev() {
                        if let Some(arg) = slots.get(*slot) {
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


// Templates live in the same per-file term arena as their callers, but their
// variables never acquire unification edges. A failed match must leave the
// next use independent. Unknown host leaves remain for the backend.
pub(super) type Instances = HashMap<String, HashMap<String, Pattern>>;

pub(super) struct Pattern {
    pub target: Id,
    pub variables: Vec<Id>,
}

#[cfg(not(rv_scanner))]
impl Pattern {
    fn bind(&self, actual: Id, terms: &Terms, links: &[Id]) -> Option<Vec<Id>> {
        let mut slots = vec![UNKNOWN; self.variables.len()];
        let mut pending = vec![(self.target, actual)];
        let mut seen = HashSet::new();
        while let Some((pattern, value)) = pending.pop() {
            if pattern == UNKNOWN || value == UNKNOWN { continue; }
            let value = root(links, value);
            if value == UNKNOWN || !seen.insert((pattern, value)) { continue; }
            let actual = terms.at(value);
            if actual.name == "?" { continue; }
            if let Ok(index) = self.variables.binary_search(&pattern) {
                if slots[index] == UNKNOWN {
                    slots[index] = value;
                } else if slots[index] != value {
                    pending.push((slots[index], value));
                }
                continue;
            }
            let expected = terms.at(root(links, pattern));
            if expected.name == "?" { continue; }
            if expected.name != actual.name || expected.args.len() != actual.args.len() {
                return None;
            }
            pending.extend(expected.args.iter().copied().zip(actual.args.iter().copied()));
        }
        Some(slots)
    }
}
