// SPDX-License-Identifier: GPL-3.0-only
//! Finite storage for records, variants and aliases. A generic parameter
//! can be in use even when a collection boundary makes it indirect.
use super::{variables, Model, Shape, Types};
use std::collections::HashMap;

pub(super) struct Site {
    name: String,
    file: usize,
    offset: usize,
    parameters: Vec<String>,
    constructors: Vec<String>,
}

pub(crate) struct Rule {
    pub owner: usize,
    pub target: usize,
    pub needs: Vec<usize>,
}

#[cfg(rv_scanner)]
use super::super::scanner::solve_layout;

// First compute the least set of argument slots that are actually used.
// Every enabled by-value dependency then contributes an edge. Traverse
// declarations iteratively so alias depth never consumes the host stack.
#[cfg(not(rv_scanner))]
fn solve_layout(count: usize, slots: usize, rules: Vec<Rule>) -> (Vec<usize>, Vec<bool>) {
    let mut ready = vec![];
    let mut pending = vec![vec![]; slots];
    let mut remaining = Vec::with_capacity(rules.len());
    for (index, rule) in rules.iter().enumerate() {
        if rule.owner >= count || (rule.target >= count && rule.target - count >= slots) {
            remaining.push(1);
            continue;
        }
        remaining.push(rule.needs.len());
        for &slot in &rule.needs {
            if let Some(queue) = pending.get_mut(slot) {
                queue.push(index);
            }
        }
        if rule.target >= count && rule.needs.is_empty() {
            ready.push(rule.target - count);
        }
    }
    let mut active = vec![false; slots];
    while let Some(slot) = ready.pop() {
        if std::mem::replace(&mut active[slot], true) {
            continue;
        }
        for &index in &pending[slot] {
            remaining[index] -= 1;
            if remaining[index] == 0 && rules[index].target >= count {
                ready.push(rules[index].target - count);
            }
        }
    }
    let mut edges = vec![vec![]; count];
    for (rule, missing) in rules.iter().zip(remaining) {
        if missing == 0 && rule.target < count {
            edges[rule.owner].push(rule.target);
        }
    }
    let mut seen = vec![false; count];
    let mut positions = vec![None; count];
    let mut path = vec![];
    let mut stack = vec![];
    for start in 0..count {
        if seen[start] {
            continue;
        }
        stack.push((start, false));
        while let Some((at, leave)) = stack.pop() {
            if leave {
                path.pop();
                positions[at] = None;
            } else if let Some(first) = positions[at] {
                path.push(at);
                return (path[first..].to_vec(), active);
            } else if !std::mem::replace(&mut seen[at], true) {
                positions[at] = Some(path.len());
                path.push(at);
                stack.push((at, true));
                stack.extend(edges[at].iter().rev().map(|&child| (child, false)));
            }
        }
    }
    (vec![], active)
}

// Supertraits are unconditional dependencies. Reuse the same iterative
// cycle finder and source order as recursive layout validation.
#[cfg(not(rv_scanner))]
pub(crate) fn dependency_cycle(count: usize, edges: Vec<(usize, usize)>) -> Vec<usize> {
    let rules = edges.into_iter()
        .map(|(owner, target)| Rule { owner, target, needs: Vec::new() }).collect();
    solve_layout(count, 0, rules).0
}

struct Plan<'a> {
    names: HashMap<&'a str, usize>,
    first: Vec<usize>,
    slots: usize,
    rules: Vec<Rule>,
    guard: Vec<usize>,
    owner: usize,
    opaque: bool,
}

impl Plan<'_> {
    fn rule(&mut self, target: usize, usage: bool) {
        let needs = if usage {
            self.guard.iter().map(|&i| i + self.slots).collect()
        } else {
            self.guard.clone()
        };
        self.rules.push(Rule {
            owner: self.owner,
            target,
            needs,
        });
    }

    fn field(&mut self, shape: &Shape, direct: bool) {
        let count = self.names.len();
        match shape {
            Shape::v_Associated(index, _) => self.field(&Shape::v_Parameter(*index), false),
            Shape::v_Parameter(index) => {
                let slot = self.first[self.owner] + *index as usize;
                if slot >= self.first[self.owner + 1] {
                    self.opaque = true;
                    return;
                }
                // Parameter i has two independent properties. One says that
                // its value is stored inline. The other says it is used at all.
                if direct {
                    self.rule(count + slot, false);
                }
                self.rule(count + self.slots + slot, true);
            }
            Shape::v_Named(name, arguments) => {
                let Some(&target) = self.names.get(name.as_str()) else {
                    // A host type can use a slot without exposing a layout.
                    for arg in arguments.as_slice() {
                        self.field(arg, false);
                    }
                    return;
                };
                if direct {
                    self.rule(target, false);
                }
                for (i, arg) in arguments.as_slice().iter().enumerate() {
                    let slot = self.first[target] + i;
                    if slot >= self.first[target + 1] {
                        self.opaque = true;
                        return;
                    }
                    self.guard.push(slot);
                    self.field(arg, direct);
                    self.guard.pop();
                }
            }
            Shape::v_Composite(kind, elements) => {
                let inline = matches!(&**kind, "array" | "tuple" | "option" | "result");
                for element in elements.as_slice() {
                    self.field(element, direct && inline);
                }
            }
            Shape::v_Opaque | Shape::v_Infer => self.opaque = true,
            Shape::v_Length(_) | Shape::v_Scalar(_) => (),
        }
    }

    fn declaration(&mut self, model: &Model, site: &Site, owner: usize) {
        self.owner = owner;
        self.opaque = false;
        if let Some((_, shape)) = model.aliases.get(&site.name) {
            self.field(shape, true);
        }
        for target in &site.constructors {
            if let Some(header) = model.functions.get(target) {
                for field in &header.params {
                    self.field(field, true);
                }
            } else {
                self.opaque = true;
            }
        }
        if self.opaque {
            for slot in self.first[owner]..self.first[owner + 1] {
                self.rule(self.names.len() + self.slots + slot, true);
            }
        }
    }
}

impl Types {
    pub fn layout_site(
        &mut self,
        item: &[String],
        file: usize,
        offset: usize,
        variants: impl Iterator<Item = String>,
    ) {
        let name = &item[1];
        let header = item[2..]
            .split(|s| matches!(s.as_str(), "(" | "{" | "="))
            .next()
            .unwrap();
        let parameters = variables(header).into_iter().map(str::to_owned).collect();
        let constructors = match item[0].as_str() {
            "struct" => vec![format!("rv_{name}")],
            "enum" => variants.map(|v| format!("rv_{name}::v_{v}")).collect(),
            _ => vec![],
        };
        self.model.layouts.push(Site {
            name: name.clone(),
            file,
            offset,
            parameters,
            constructors,
        });
    }

    pub fn layout_problem(&self) -> Option<(usize, usize, String)> {
        let sites = &self.model.layouts;
        if sites.is_empty() {
            return None;
        }
        let mut names = HashMap::new();
        let mut first = Vec::with_capacity(sites.len() + 1);
        let mut slots = 0;
        for (i, site) in sites.iter().enumerate() {
            if names.insert(site.name.as_str(), i).is_some() {
                return None;
            }
            first.push(slots);
            slots += site.parameters.len();
        }
        first.push(slots);
        let mut plan = Plan {
            names,
            first,
            slots,
            rules: vec![],
            guard: vec![],
            owner: 0,
            opaque: false,
        };
        for (i, site) in sites.iter().enumerate() {
            plan.declaration(&self.model, site, i);
        }
        if plan.rules.is_empty() && slots == 0 {
            return None;
        }
        let (cycle, active) = solve_layout(sites.len(), 2 * slots, plan.rules);
        if let Some(&id) = cycle.first() {
            let site = &sites[id];
            let path = cycle
                .iter()
                .map(|&id| sites[id].name.as_str())
                .collect::<Vec<_>>()
                .join(" -> ");
            let message = format!("recursive value has no finite size: {path}\n  = wrap a recursive field in box<T> or store children in list<T>");
            return Some((site.file, site.offset, message));
        }
        for (i, site) in sites.iter().enumerate() {
            for (index, name) in site.parameters.iter().enumerate() {
                if !active[slots + plan.first[i] + index] {
                    let message = format!("unused type parameter {name} in {}\n  = use {name} in a field outside the recursive references or remove it", site.name);
                    return Some((site.file, site.offset, message));
                }
            }
        }
        None
    }
}
