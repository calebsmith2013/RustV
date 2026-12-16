// SPDX-License-Identifier: GPL-3.0-only
//! Validate type applications even when no constructor is called.
use super::{bounds, standard, variables, Definition, Model, Shape, Types, UNKNOWN};
use std::collections::{BTreeSet, HashMap, HashSet};

pub fn ordered_key(name: &str) -> bool {
    matches!(name, "map" | "map_key_view" | "map_value_view" | "set")
}

impl Model {
    // A reference to an ordinary alias needs no extra expansion. Mark
    // callers of constrained types by walking the reverse graph once,
    // after discovery of every source file. Alias cycles terminate here
    // and are diagnosed by the declaration pass.
    fn constrained_alias(&self, name: &str) -> Option<&(usize, Shape)> {
        let body = self.aliases.get(name)?;
        let constrained = self.constrained_aliases.get_or_init(|| {
            let mut incoming: HashMap<&str, Vec<&str>> = HashMap::new();
            let mut todo = Vec::new();
            for (name, (_, shape)) in &self.aliases {
                let mut work = vec![shape];
                while let Some(shape) = work.pop() {
                    let (target, children) = match shape {
                        Shape::Named(target, children) => (target.as_str(), children),
                        Shape::Composite(target, children) => (*target, children),
                        _ => continue,
                    };
                    if children.is_empty() {
                        continue;
                    }
                    if self.aliases.contains_key(target) {
                        incoming.entry(target).or_default().push(name);
                    } else if !self.requirements(target).1.is_empty() {
                        todo.push(name.as_str());
                        break;
                    }
                    work.extend(children);
                }
            }
            let mut seen = HashSet::new();
            while let Some(target) = todo.pop() {
                if seen.insert(target.to_owned()) {
                    if let Some(parents) = incoming.get(target) {
                        todo.extend(parents);
                    }
                }
            }
            seen
        });
        constrained.contains(name).then_some(body)
    }

    fn requirements(&self, name: &str) -> (Option<Definition>, &[(usize, String)]) {
        if ordered_key(name) {
            static KEY: std::sync::LazyLock<[(usize, String); 1]> =
                std::sync::LazyLock::new(|| [(0, "ord".to_owned())]);
            return (None, &*KEY);
        }
        if let Some((module, item)) = name.split_once('.') {
            if let Some(entry) = standard::library_type(module, item) {
                return (None, &entry.bounds);
            }
        } else if let Some((definition, bounds)) = self.type_bounds.get(name) {
            return (Some(*definition), bounds);
        }
        (None, &[])
    }
}

impl Types {
    // Collect once, independently of constructor or variant signatures.
    // An enum can have no payloads or even no variants.
    pub fn type_requirements(&mut self, item: &[String], file: usize, offset: usize) {
        if item.get(2).is_none_or(|word| word != "<") {
            return;
        }
        let end = super::super::generics::after(item, 2);
        let requirements = bounds(&item[2..end]);
        if requirements.is_empty() { return; }
        let kind = match item[0].as_str() {
            "trait" => "trait",
            "struct" => "record",
            _ => "enum",
        };
        let params = &item[2..end];
        let applied = super::trait_types::applications(params, &variables(params), &self.imports, 0);
        if !applied.is_empty() {
            self.model.type_applications.insert(item[1].clone(), applied);
        }
        self.model.type_bounds.insert(
            item[1].clone(),
            (Definition { file, offset, kind }, requirements),
        );
    }

    pub fn bind_type_header(&mut self, header: &[String]) {
        let requirements = bounds(header);
        let names = variables(header);
        for (slot, &name) in names.iter().enumerate() {
            let bounds = requirements
                .iter()
                .filter(|(i, _)| *i == slot)
                .map(|(_, bound)| bound.clone())
                .collect();
            let id = self.graph.parameter(name, bounds);
            if !self.model.associated.is_empty() {
                let bounds = self.graph.parameter_bounds(id).to_vec();
                self.model.install_members(&mut self.graph, &self.rules, id, name, &bounds);
            }
            self.active.insert(name.to_owned(), id);
        }
        let uses = super::trait_types::applications(header, &names, &self.imports, 0);
        if !uses.is_empty() {
            let slots = names.iter().map(|name| self.active[*name]).collect::<Vec<_>>();
            self.model.apply_traits(&mut self.graph, None, &uses, &slots);
        }
    }

    // Conditional derives depend on the type arguments supplied by the
    // caller. Validate fixed parts here, including aliases and containers.
    pub fn field_bound(&mut self, site: usize, words: &[String], parameters: &BTreeSet<String>, bound: &str) {
        let names: Vec<_> = parameters.iter().map(String::as_str).collect();
        let shape = Shape::read(words, &names, Some(&self.imports));
        let id = shape.instance(&mut self.graph, &self.model, &[]);
        self.graph.bound(site, id, bound, None);
    }

    pub fn type_use(
        &mut self,
        site: usize,
        module: Option<&str>,
        item: &str,
        tail: &[String],
        count: usize,
        parameters: &BTreeSet<String>,
    ) {
        let (definition, requirements, alias) = if let Some(module) = module {
            // A host, Cargo or package import can reuse a library name.
            let Some(resolved) = self.imports.get(module) else {
                // Both type parsers recognize Lantern's reserved type path.
                // The matching import is still required in this source.
                if module == "lantern" {
                    self.graph.note(site - 2, "E0433",
                        "unknown type module lantern\n  = add `use lantern;` at the top of this file".into());
                }
                return;
            };
            match standard::check_type(resolved, item, count) {
                Ok(entry) => (None, entry.bounds.as_slice(), None),
                Err((code, message)) => {
                    self.graph.note(site, code, message);
                    return;
                }
            }
        } else {
            let (definition, requirements) = self.model.requirements(item);
            // A generic alias is a template. Check forwarded requirements
            // where its parameters are supplied, not with invented types.
            let alias = if !parameters.is_empty() && self.active.is_empty() {
                None
            } else {
                self.model.constrained_alias(item)
            };
            (definition, requirements, alias)
        };
        if count == 0 || (requirements.is_empty() && alias.is_none()) {
            return;
        }
        // Skip the opening angle bracket. Shape parsing consumes a full
        // tuple, callback or qualified application, including internal commas.
        let names: Vec<_> = parameters.iter().map(String::as_str).collect();
        let slots: Vec<_> = names
            .iter()
            .map(|name| self.active.get(*name).copied().unwrap_or(UNKNOWN))
            .collect();
        let mut cursor = 1;
        let mut args = Vec::with_capacity(count);
        let mut positions = Vec::with_capacity(count);
        for i in 0..count {
            positions.push(site + 1 + cursor);
            let Some(shape) = Shape::parse(tail, &mut cursor, &names, Some(&self.imports), 0)
            else {
                return;
            };
            args.push(shape.instance(&mut self.graph, &self.model, &slots));
            if i + 1 < count {
                if tail.get(cursor).is_none_or(|word| word != ",") {
                    return;
                }
                cursor += 1;
            }
        }
        for (slot, bound) in requirements {
            if let Some(&id) = args.get(*slot) {
                self.graph.bound(positions[*slot], id, bound, definition);
            }
        }

        if module.is_none() {
            if let Some(applied) = self.model.type_applications.get(item) {
                self.model.apply_traits(&mut self.graph, Some(site), applied, &args);
            }
        }

        // A transparent alias can wrap a constrained type in a collection
        // or rearrange its slots. Only walk the graph introduced by the
        // substitution. Arguments themselves have their own source checks.
        let Some((arity, body)) = alias else { return };
        if count != *arity || args.iter().all(|&id| id == UNKNOWN) {
            return;
        }
        // Scalar IDs are interned. Distinct argument slots must still
        // point to the correct occurrence in Reordered<f64, f64>.
        for (id, &position) in args.iter_mut().zip(&positions) {
            let slot = self.graph.fresh();
            self.graph.expect(position, slot, *id);
            *id = slot;
        }
        let mut pending = vec![body.instance(&mut self.graph, &self.model, &args)];
        let mut seen: HashSet<_> = args.iter().copied().collect();
        let mut checks = Vec::new();
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some((name, parts)) = self.graph.parts(id) else {
                continue;
            };
            if parts.is_empty() {
                continue;
            }
            pending.extend_from_slice(parts);
            let (definition, bounds) = self.model.requirements(name);
            for (slot, bound) in bounds {
                if let Some(&part) = parts.get(*slot) {
                    let pos = args
                        .iter()
                        .position(|&arg| arg == part)
                        .map_or(if count == 1 { positions[0] } else { site }, |i| {
                            positions[i]
                        });
                    checks.push((pos, part, bound, definition));
                }
            }
        }
        for (pos, part, bound, definition) in checks {
            self.graph.bound(pos, part, bound, definition);
        }
    }
}
