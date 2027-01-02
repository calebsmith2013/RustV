// SPDX-License-Identifier: GPL-3.0-only
//! An associated type is selected by the receiver. A rigid parameter gets a
//! distinct identity with the declared bounds. A concrete value substitutes
//! its implementation's parameters. Unknown receivers defer the projection.
use super::super::inference::Read;
use super::{variables, Graph, Id, Model, Rules, Shape, Types, UNKNOWN};

#[cfg(not(rv_scanner))]
fn check_associated(
    contract: &str,
    required: Vec<String>,
    supplied: Vec<String>,
) -> Option<(usize, String)> {
    for (i, name) in supplied.iter().enumerate() {
        if !required.contains(name) {
            return Some((
                i,
                format!("associated type {name} is not part of trait {contract}"),
            ));
        }
        if supplied[..i].contains(name) {
            return Some((
                i,
                format!("duplicate associated type {name} for {contract}"),
            ));
        }
    }
    for name in required {
        if !supplied.contains(&name) {
            return Some((
                supplied.len(),
                format!("missing associated type {name} for trait {contract}"),
            ));
        }
    }
    None
}

impl Types {
    pub fn associated_declaration(&mut self, contract: &str, item: &[String]) {
        let bounds = super::bounds(&item[2..])
            .into_iter()
            .map(|(_, bound)| bound)
            .collect();
        self.model
            .associated
            .entry(contract.to_owned())
            .or_default()
            .insert(item[1].clone(), bounds);
    }

    pub fn associated_definition(
        &mut self,
        owner: &str,
        contract: &str,
        parameters: &[String],
        item: &[String],
    ) {
        let Some(data) = self
            .model
            .implementations
            .get_mut(owner)
            .and_then(|m| m.get_mut(contract))
        else {
            return;
        };
        if item.len() < 4 || item[2] != "=" {
            return;
        }
        let shape = Shape::read(&item[3..], &variables(parameters), Some(&self.imports));
        data.associated.insert(item[1].clone(), shape);
    }

    pub fn has_member(&self, contract: &str, name: &str) -> bool {
        self.model
            .associated
            .get(contract)
            .is_some_and(|items| items.contains_key(name))
    }

    pub fn member_bounds(&mut self, pos: usize, contract: &str, name: &str, ty: Id) {
        if let Some(bounds) = self
            .model
            .associated
            .get(contract)
            .and_then(|items| items.get(name))
        {
            for bound in bounds {
                self.graph.bound(pos, ty, bound, None);
            }
        }
    }

    #[cfg(rv_scanner)]
    pub fn associated_names(&self, contract: &str) -> Vec<String> {
        self.model.associated.get(contract).into_iter().flat_map(|m| m.keys().cloned()).collect()
    }

    #[cfg(not(rv_scanner))]
    pub fn check_types(&self, contract: &str, supplied: Vec<String>) -> Option<(usize, String)> {
        let members = self.model.associated.get(contract);
        if members.is_none() && supplied.is_empty() {
            return None;
        }
        let required = members
            .into_iter()
            .flat_map(|map| map.keys().cloned())
            .collect();
        check_associated(contract, required, supplied)
    }

    #[cfg(rv_scanner)]
    pub fn check_projection(&mut self, pos: usize, owner: &str, name: &str) {
        use super::super::scanner::{rv_projection_problem, rv_ProjectionProblem as Problem};
        let problem = rv_projection_problem(owner.into(), name.into(), self.active.get(owner).copied(),
            |id| self.model.associated_type(&mut self.graph, pos, id, name));
        match problem {
            Some(Problem::v_Unbound(message)) => self.graph.note(pos, "E0223", message),
            Some(Problem::v_Ambiguous(message)) => self.graph.note(pos, "E0220", message),
            None => (),
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn check_projection(&mut self, pos: usize, owner: &str, name: &str) {
        let Some(&id) = self.active.get(owner) else {
            self.graph.note(
                pos,
                "E0223",
                format!("associated type {owner}::{name} needs Self or a bounded type parameter"),
            );
            return;
        };
        let ty = self.model.associated_type(&mut self.graph, pos, id, name);
        if ty == UNKNOWN {
            self.graph.note(
                pos,
                "E0220",
                format!("no unique associated type {name} on {owner}"),
            );
        }
    }
}

impl Model {
    #[cfg(rv_scanner)]
    pub(super) fn install_members(
        &self, graph: &mut Graph, rules: &Rules, id: Id, name: &str, bounds: &[String],
    ) {
        use super::super::scanner::{rv_member_bindings, rv_MemberBinding as Binding, RvList};
        if self.associated.is_empty() || bounds.is_empty() { return; }
        let owners = super::super::scanner::rv_trait_lineage(
            RvList::new(bounds.to_vec()), !rules.parents.empty(), 0,
            |ty| rules.parents.get(&ty).map(|(direct, _)| RvList::new(direct.to_vec())),
            |ty| self.associated.contains_key(&ty),
        ).into_vec();
        let mut items = owners.iter().flat_map(|contract| &self.associated[contract]);
        rv_member_bindings(name.into(),
            || items.next().map(|(key, bounds)| (key.clone(), RvList::new(bounds.clone()))),
            |step| match step {
                Binding::v_Allocate(label, requirements) =>
                    graph.parameter(&label, requirements.into_vec()),
                Binding::v_Contains(key) => graph.associated.contains_key(&(id, key)) as u64,
                Binding::v_Save(key, ty) => {
                    graph.associated.insert((id, key), ty);
                    UNKNOWN
                }
            },
        );
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn install_members(
        &self,
        graph: &mut Graph,
        rules: &Rules,
        id: Id,
        name: &str,
        bounds: &[String],
    ) {
        if self.associated.is_empty() || bounds.is_empty() {
            return;
        }
        for contract in rules.parents.walk(bounds.iter().map(String::as_str)) {
            let Some(members) = self.associated.get(contract) else {
                continue;
            };
            for (key, requirements) in members {
                let ty = graph.parameter(&format!("{name}::{key}"), requirements.clone());
                graph
                    .associated
                    .entry((id, key.clone()))
                    .and_modify(|old| *old = UNKNOWN)
                    .or_insert(ty);
            }
        }
    }

    #[cfg(rv_scanner)]
    pub(super) fn associated_type(&self, graph: &mut Graph, pos: usize, source: Id, name: &str) -> Id {
        use super::super::scanner::{rv_member_projection, rv_MemberAction as Action};
        let key = (source, name.to_owned());
        let cached = graph.associated.get(&key).copied();
        let owner = graph.parts(source).map(|(kind, _)| kind.to_owned());
        let mut selected = None;
        rv_member_projection(owner.clone(), cached, |action| match action {
            Action::v_Defer => graph.defer_read(pos, source, Read::v_Associated(name.to_owned())),
            Action::v_Matches => {
                let mut choices = owner.as_ref().and_then(|kind| self.implementations.get(kind))
                    .into_iter().flat_map(|all| all.values())
                    .filter_map(|data| data.associated.get(name).map(|shape| (data, shape)));
                selected = choices.next();
                selected.is_some() as u64 + choices.next().is_some() as u64
            }
            Action::v_Store(id) => {
                graph.associated.insert(key.clone(), id);
                UNKNOWN
            }
            Action::v_Instantiate => {
                let (data, shape) = selected.expect("one associated type implementation");
                let signature = &data.signature;
                let slots = super::trait_types::instance_slots(
                    &signature.p_target, source, graph, signature.p_parameters as usize,
                );
                shape.instance(graph, self, &slots)
            }
        })
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn associated_type(
        &self,
        graph: &mut Graph,
        pos: usize,
        source: Id,
        name: &str,
    ) -> Id {
        if source == UNKNOWN {
            return UNKNOWN;
        }
        let key = (source, name.to_owned());
        if let Some(&member) = graph.associated.get(&key) {
            return member;
        }
        let Some((owner, _)) = graph.parts(source) else {
            return UNKNOWN;
        };
        if owner == "?" {
            return graph.defer_read(pos, source, Read::v_Associated(name.to_owned()));
        }
        let Some(implementations) = self.implementations.get(owner) else {
            return UNKNOWN;
        };
        let mut candidates = implementations
            .values()
            .filter_map(|data| data.associated.get(name).map(|shape| (data, shape)));
        let Some((data, shape)) = candidates.next() else {
            return UNKNOWN;
        };
        if candidates.next().is_some() {
            return UNKNOWN;
        }
        let slots = super::trait_types::instance_slots(&data.target, source, graph, data.parameters);
        // Guard recursive requests and share repeated projections.
        graph.associated.insert(key.clone(), UNKNOWN);
        let ty = shape.instance(graph, self, &slots);
        graph.associated.insert(key, ty);
        ty
    }
}
