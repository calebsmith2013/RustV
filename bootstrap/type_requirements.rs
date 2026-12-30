// SPDX-License-Identifier: GPL-3.0-only
//! Validate type applications even when no constructor is called.
use super::{standard, Definition, Id, Model, Shape, Types};
#[cfg(not(rv_scanner))]
use super::{bounds, variables, UNKNOWN};
use std::collections::BTreeSet;
#[cfg(not(rv_scanner))]
use std::collections::{HashMap, HashSet};

#[cfg(rv_scanner)]
use super::shape_adapter::constrained_shapes;
#[cfg(rv_scanner)]
use super::super::scanner::{
    rv_application_arguments, rv_requirement_checks, rv_requirement_target,
    rv_RequirementTarget as Target, RvList,
};
#[cfg(rv_scanner)]
fn ordered_key(name: &str) -> bool {
    super::super::scanner::rv_ordered_key(name.to_owned())
}

#[cfg(not(rv_scanner))]
fn constrained_shapes(
    words: &[String], names: &[&str], imports: &super::Imports, count: usize,
) -> Vec<(usize, Shape)> {
    let mut cursor = 1;
    let mut slots = Vec::with_capacity(count);
    for i in 0..count {
        let start = cursor;
        let Some(shape) = Shape::parse(words, &mut cursor, names, Some(imports), 0) else { break };
        slots.push((start, shape));
        if i + 1 < count {
            if words.get(cursor).is_none_or(|word| word != ",") { break; }
            cursor += 1;
        }
    }
    slots
}

#[cfg(not(rv_scanner))]
pub fn ordered_key(name: &str) -> bool {
    matches!(name, "map" | "map_key_view" | "map_value_view" | "set")
}

impl Model {
    #[cfg(rv_scanner)]
    pub(super) fn bind_parameter(
        &self, graph: &mut super::Graph, rules: &super::Rules,
        active: &mut std::collections::HashMap<String, Id>, name: String, bounds: Vec<String>,
    ) -> Id {
        let id = graph.parameter(&name, bounds);
        if !self.associated.is_empty() {
            let bounds = graph.parameter_bounds(id).to_vec();
            self.install_members(graph, rules, id, &name, &bounds);
        }
        active.insert(name, id);
        id
    }

    // A reference to an ordinary alias needs no extra expansion. Mark
    // callers of constrained types by walking the reverse graph once,
    // after discovery of every source file. Alias cycles terminate here
    // and are diagnosed by the declaration pass.
    #[cfg(rv_scanner)]
    fn constrained_alias(&self, name: &str) -> Option<&(usize, Shape)> {
        use super::super::scanner::{rv_constrained_aliases, RvList};
        let body = self.aliases.get(name)?;
        let constrained = self.constrained_aliases.get_or_init(|| {
            let (names, mut nodes): (Vec<_>, Vec<_>) = self.aliases.iter()
                .map(|(name, (_, shape))| (name.clone(), shape))
                .unzip();
            rv_constrained_aliases(RvList::new(names), |id| {
                let (name, children) = match nodes[id as usize] {
                    Shape::v_Named(name, children) => (name.as_str(), children),
                    Shape::v_Composite(name, children) => (name.as_str(), children),
                    _ => return None,
                };
                let first = nodes.len() as u64;
                nodes.extend(children.as_slice());
                Some((name.to_owned(), first, children.len() as u64))
            }, |target| !self.requirements(&target).1.is_empty())
                .into_vec().into_iter().collect()
        });
        constrained.contains(name).then_some(body)
    }

    #[cfg(not(rv_scanner))]
    fn constrained_alias(&self, name: &str) -> Option<&(usize, Shape)> {
        let body = self.aliases.get(name)?;
        let constrained = self.constrained_aliases.get_or_init(|| {
            let mut incoming: HashMap<&str, Vec<&str>> = HashMap::new();
            let mut todo = Vec::new();
            for (name, (_, shape)) in &self.aliases {
                let mut work = vec![shape];
                while let Some(shape) = work.pop() {
                    let (target, children) = match shape {
                        Shape::v_Named(target, children) => (target.as_str(), children),
                        Shape::v_Composite(target, children) => (*target, children),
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
        use super::super::generics;
        #[cfg(rv_scanner)]
        let (params, header) = {
            use super::super::{declarations, modules, scanner::rv_declared_requirements};
            let Some(words) = item.get(2..) else { return };
            let Some((end, row)) = rv_declared_requirements(
                words.len() as u64, declarations::punctuation(words),
                |i| words[i as usize] == "const", |i| modules::ident(&words[i as usize]),
            ) else { return };
            (&words[..end as usize], generics::borrowed(words, &row))
        };
        #[cfg(not(rv_scanner))]
        let (params, header) = {
            if item.get(2).is_none_or(|word| word != "<") { return; }
            let params = &item[2..generics::after(item, 2)];
            let header = generics::parameters(params);
            if header.bounds.is_empty() { return; }
            (params, header)
        };
        let requirements = header.bounds.iter().map(|&(i, _, name)| (i, name.to_owned())).collect();
        let kind = match item[0].as_str() {
            "trait" => "trait",
            "struct" => "record",
            _ => "enum",
        };
        let applied = super::trait_types::applied_bounds(params, &header.applied, &header.names, &self.imports, 0);
        if !applied.is_empty() {
            self.model.type_applications.insert(item[1].clone(), applied);
        }
        self.model.type_bounds.insert(
            item[1].clone(),
            (Definition { file, offset, kind }, requirements),
        );
    }

    #[cfg(rv_scanner)]
    pub fn bind_type_header(&mut self, header: &[String]) {
        use super::super::{generics, scanner::rv_header_parameters};
        let row = generics::read_header(header);
        let slots = rv_header_parameters(row.clone(), |i| header[i as usize].clone(),
            |name, bounds| self.model.bind_parameter(
                &mut self.graph, &self.rules, &mut self.active, name, bounds.into_vec(),
            ));
        if !row.p_applied.as_slice().is_empty() {
            let params = generics::borrowed(header, &row);
            let uses = super::trait_types::applied_bounds(header, &params.applied, &params.names, &self.imports, 0);
            self.model.apply_traits(&mut self.graph, None, &uses, slots.as_slice());
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn bind_type_header(&mut self, header: &[String]) {
        let requirements = bounds(header);
        let names = variables(header);
        let length = super::super::generics::length_slot(header);
        for (slot, &name) in names.iter().enumerate() {
            let bounds = requirements
                .iter()
                .filter(|(i, _)| *i == slot)
                .map(|(_, bound)| bound.clone())
                .collect();
            let id = self.graph.parameter(name, if length == Some(slot) {
                super::super::generics::length_bounds()
            } else { bounds });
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

    #[cfg(rv_scanner)]
    fn apply_requirements(
        graph: &mut super::Graph, site: usize, definition: Option<Definition>,
        bounds: &[(usize, String)], args: &[Id], positions: RvList<u64>,
    ) {
        rv_requirement_checks(site as u64, bounds.len() as u64,
            |key| bounds[key as usize].0 as u64,
            |slot| args.get(slot as usize).copied(), positions,
            |pos, id, key| graph.bound(pos as usize, id, &bounds[key as usize].1, definition));
    }

    // Literal and constructor arguments can be inferred without a type
    // annotation. Apply the same requirements to their resolved slots.
    pub fn collection_type(&mut self, site: usize, name: &'static str, args: &[Id]) -> Id {
        let (definition, bounds) = self.model.requirements(name);
        #[cfg(rv_scanner)]
        if !bounds.is_empty() {
            Self::apply_requirements(&mut self.graph, site, definition, bounds, args, RvList::new(Vec::new()));
        }
        #[cfg(not(rv_scanner))]
        for (slot, bound) in bounds {
            if let Some(&id) = args.get(*slot) {
                self.graph.bound(site, id, bound, definition);
            }
        }
        self.graph.term(name, args)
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
        #[cfg(rv_scanner)]
        let (definition, requirements, alias) = match rv_requirement_target(
            module.map(str::to_owned), !parameters.is_empty(), !self.active.is_empty(),
            |name| self.imports.get(&name).cloned(),
        ) {
            Target::v_External => return,
            Target::v_Missing(message) => {
                self.graph.note(site - 2, "E0433", message);
                return;
            }
            Target::v_Library(name) => match standard::check_type(&name, item, count) {
                Ok(entry) => (None, entry.bounds.as_slice(), None),
                Err((code, message)) => {
                    self.graph.note(site, code, message);
                    return;
                }
            },
            Target::v_Local(expand) => {
                let (definition, requirements) = self.model.requirements(item);
                let alias = expand.then(|| self.model.constrained_alias(item)).flatten();
                (definition, requirements, alias)
            }
        };
        #[cfg(not(rv_scanner))]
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
        #[cfg(rv_scanner)]
        let (args, positions) = {
            let mut shapes = constrained_shapes(tail, &names, &self.imports, count).into_iter();
            let Some((args, positions)) = rv_application_arguments(
                site as u64, count as u64, names.len() as u64,
                |i| self.active.get(names[i as usize]).copied(),
                |slots| {
                    let (offset, shape) = shapes.next()?;
                    let id = shape.instance(&mut self.graph, &self.model, slots.as_slice());
                    Some((offset as u64, id))
                },
            ) else { return; };
            Self::apply_requirements(&mut self.graph, site, definition, requirements,
                args.as_slice(), positions.clone());
            (args, positions)
        };
        #[cfg(not(rv_scanner))]
        let (args, positions) = {
            let slots: Vec<_> = names
                .iter()
                .map(|name| self.active.get(*name).copied().unwrap_or(UNKNOWN))
                .collect();
            let mut args = Vec::with_capacity(count);
            let mut positions = Vec::with_capacity(count);
            for (offset, shape) in constrained_shapes(tail, &names, &self.imports, count) {
                positions.push(site + 1 + offset);
                args.push(shape.instance(&mut self.graph, &self.model, &slots));
            }
            if args.len() != count { return; }
            for (slot, bound) in requirements {
                if let Some(&id) = args.get(*slot) {
                    self.graph.bound(positions[*slot], id, bound, definition);
                }
            }
            (args, positions)
        };

        if module.is_none() {
            if let Some(applied) = self.model.type_applications.get(item) {
                self.model.apply_traits(&mut self.graph, Some(site), applied, args.as_slice());
            }
        }

        // A transparent alias can wrap a constrained type in a collection
        // or rearrange its slots. Only walk the graph introduced by the
        // substitution. Arguments themselves have their own source checks.
        let Some((arity, body)) = alias else { return };
        Self::check_alias_use(&mut self.graph, &self.model, site, *arity, body, args, positions);
    }

    #[cfg(rv_scanner)]
    fn check_alias_use(
        graph: &mut super::Graph, model: &Model, site: usize, arity: usize,
        body: &Shape, args: RvList<Id>, positions: RvList<u64>,
    ) {
        use super::super::scanner::{rv_alias_checks, rv_alias_slots};
        let Some(slots) = rv_alias_slots(arity as u64, args, positions.clone(), |pos, id| {
            let slot = graph.fresh();
            graph.expect(pos as usize, slot, id);
            slot
        }) else { return; };
        let root = body.instance(graph, model, slots.as_slice());
        let mut rules = Vec::new();
        let checks = rv_alias_checks(site as u64, root, slots, positions, |id| {
            let (name, parts) = graph.parts(id)?;
            let (definition, bounds) = model.requirements(name);
            let keys = bounds.iter().map(|(slot, bound)| {
                let key = rules.len() as u64;
                rules.push((bound, definition));
                (*slot as u64, key)
            }).collect();
            Some((RvList::new(parts.to_vec()), RvList::new(keys)))
        });
        for (pos, part, key) in checks.into_vec() {
            let (bound, definition) = rules[key as usize];
            graph.bound(pos as usize, part, bound, definition);
        }
    }

    #[cfg(not(rv_scanner))]
    fn check_alias_use(graph: &mut super::Graph, model: &Model, site: usize, arity: usize, body: &Shape, mut args: Vec<Id>, positions: Vec<usize>) {
        let count = args.len();
        if count != arity || args.iter().all(|&id| id == UNKNOWN) {
            return;
        }
        // Scalar IDs are interned. Distinct argument slots must still
        // point to the correct occurrence in Reordered<f64, f64>.
        for (id, &position) in args.iter_mut().zip(&positions) {
            let slot = graph.fresh();
            graph.expect(position, slot, *id);
            *id = slot;
        }
        let mut pending = vec![body.instance(graph, model, &args)];
        let mut seen: HashSet<_> = args.iter().copied().collect();
        let mut checks = Vec::new();
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some((name, parts)) = graph.parts(id) else {
                continue;
            };
            if parts.is_empty() {
                continue;
            }
            pending.extend_from_slice(parts);
            let (definition, bounds) = model.requirements(name);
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
            graph.bound(pos, part, bound, definition);
        }
    }
}
