// SPDX-License-Identifier: GPL-3.0-only
//! Trait applications carry type arguments between a receiver and a
//! signature. Resolve them alongside delayed field reads so an argument
//! appearing later in the call can determine an earlier parameter.
use super::super::{generics, inference::Read};
use super::{variables, Graph, Id, Imports, Model, Shape, Types, UNKNOWN};

#[cfg(rv_scanner)]
use super::super::scanner::{rv_TraitInstance, RvList};
#[cfg(rv_scanner)]
pub(super) use super::super::scanner::rv_SourceConstraint as Application;

#[cfg(not(rv_scanner))]
pub(super) struct Application {
    pub slot: usize,
    pub name: String,
    pub args: Vec<Shape>,
    pub associated: Vec<(String, Shape)>,
}

#[cfg(rv_scanner)]
pub(super) struct Instance {
    pub signature: rv_TraitInstance,
    pub associated: std::collections::HashMap<String, Shape>,
}

#[cfg(not(rv_scanner))]
pub(super) struct Instance {
    pub target: Shape,
    pub associated: std::collections::HashMap<String, Shape>,
    pub parameters: usize,
    pub args: Vec<Shape>,
}

#[cfg(not(rv_scanner))]
fn arguments(
    words: &[String],
    names: &[&str],
    imports: &Imports,
) -> (Vec<Shape>, Vec<(String, Shape)>) {
    let mut fields = vec![];
    let mut args = vec![];
    if words.first().is_none_or(|w| w != "<") {
        return (args, fields);
    }
    let mut pos = 1;
    while words.get(pos).is_some_and(|word| word != ">") {
        let label = if words.get(pos + 1).is_some_and(|word| word == "=") {
            let name = words[pos].clone();
            pos += 2;
            Some(name)
        } else {
            None
        };
        let Some(shape) = Shape::parse(words, &mut pos, names, Some(imports), 0) else {
            break;
        };
        if let Some(name) = label {
            fields.push((name, shape));
        } else {
            args.push(shape);
        }
        if words.get(pos).is_none_or(|word| word != ",") {
            break;
        }
        pos += 1;
    }
    (args, fields)
}

pub(super) fn applications(
    words: &[String],
    names: &[&str],
    imports: &Imports,
    offset: usize,
) -> Vec<Application> {
    if words.len() < 5 { return vec![]; }
    applied_bounds(words, &generics::parameters(words).applied, names, imports, offset)
}

#[cfg(not(rv_scanner))]
pub(super) fn application(
    words: &[String], slot: usize, at: usize, names: &[&str], imports: &Imports,
) -> Application {
    let (args, associated) = arguments(&words[at + 1..], names, imports);
    Application { slot, name: words[at].clone(), args, associated }
}

#[cfg(rv_scanner)]
pub(super) fn applied_bounds(
    words: &[String], locations: &[(usize, usize)], names: &[&str], imports: &Imports, offset: usize,
) -> Vec<Application> {
    if locations.is_empty() { return vec![]; }
    let (tokens, scope) = super::shape_adapter::source(words, names, imports);
    let sites = locations.iter().map(|&(slot, at)| (slot as u64, at as u64)).collect();
    super::super::scanner::rv_trait_constraints(tokens, scope, RvList::new(sites), offset as u64).into_vec()
}

#[cfg(not(rv_scanner))]
pub(super) fn applied_bounds(
    words: &[String], locations: &[(usize, usize)], names: &[&str], imports: &Imports, offset: usize,
) -> Vec<Application> {
    locations.iter().map(|&(slot, at)| application(words, offset + slot, at, names, imports)).collect()
}

impl Types {
    #[cfg(rv_scanner)]
    pub fn implementation(
        &mut self, parameters: &[String], target: &[String], contract: &[String],
    ) {
        let names = variables(parameters);
        let (target, owner) = super::shape_adapter::source(target, &names, &self.imports);
        let (contract, scope) = super::shape_adapter::source(contract, &names, &self.imports);
        if let Some((owner, name, signature)) =
            super::super::scanner::rv_trait_instance(target, owner, contract, scope)
        {
            self.model.implementations.entry(owner).or_default()
                .insert(name, Instance { signature, associated: Default::default() });
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn implementation(
        &mut self,
        parameters: &[String],
        target: &[String],
        contract: &[String],
    ) {
        let Some(name) = contract.first() else { return };
        let Some(owner) = target.first() else { return };
        let names = variables(parameters);
        let instance = Instance {
            target: Shape::read(target, &names, Some(&self.imports)),
            parameters: names.len(),
            args: arguments(&contract[1..], &names, &self.imports).0,
            associated: Default::default(),
        };
        self.model
            .implementations
            .entry(owner.clone())
            .or_default()
            .insert(name.clone(), instance);
    }
}

#[cfg(rv_scanner)]
pub(super) fn instance_slots(shape: &Shape, source: Id, graph: &Graph, count: usize) -> Vec<Id> {
    use super::super::scanner::{rv_receiver_slots, RvList};
    rv_receiver_slots(count as u64, source, shape.clone(), |id| {
        graph.parts(id).map(|(_, fields)| RvList::new(fields.to_vec()))
    }).into_vec()
}

#[cfg(not(rv_scanner))]
pub(super) fn instance_slots(shape: &Shape, source: Id, graph: &Graph, count: usize) -> Vec<Id> {
    let mut slots = vec![UNKNOWN; count];
    match_slots(shape, source, graph, &mut slots);
    slots
}

// Find how the implementation names its parameters, including reordered
// arguments and parameters nested inside a type on the receiver.
#[cfg(not(rv_scanner))]
fn match_slots(shape: &Shape, id: Id, graph: &Graph, slots: &mut [Id]) {
    match shape {
        Shape::v_Parameter(i) => {
            if let Some(slot) = slots.get_mut(*i) {
                *slot = id;
            }
        }
        Shape::v_Named(_, args) | Shape::v_Composite(_, args) => {
            if let Some((_, fields)) = graph.parts(id) {
                for (arg, &item) in args.iter().zip(fields) {
                    match_slots(arg, item, graph, slots);
                }
            }
        }
        _ => (),
    }
}

impl Model {
    #[cfg(rv_scanner)]
    pub(super) fn apply_traits(
        &self, graph: &mut Graph, site: Option<usize>, uses: &[Application], slots: &[Id],
    ) {
        use super::super::scanner::{rv_apply_trait_slots, rv_TraitStep as Step};
        if uses.is_empty() { return; }
        rv_apply_trait_slots(RvList::new(slots.to_vec()), RvList::new(uses.to_vec()), site.is_some(), |step| {
            match step {
                Step::v_Instantiate(shape) => shape.instance(graph, self, slots),
                Step::v_Project(receiver, name) => self.associated_type(graph, site.unwrap(), receiver, &name),
                Step::v_Argument(receiver, name, index) =>
                    graph.trait_argument(site.unwrap(), receiver, &name, index as usize),
                Step::v_BindMember(receiver, name, id) => {
                    graph.associated.insert((receiver, name), id);
                    UNKNOWN
                }
                Step::v_BindArguments(receiver, name, ids) => {
                    graph.arguments.insert((receiver, name), ids.into_vec());
                    UNKNOWN
                }
                Step::v_Expect(expected, actual) => {
                    graph.expect(site.unwrap(), expected, actual);
                    UNKNOWN
                }
            }
        });
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn apply_traits(
        &self,
        graph: &mut Graph,
        site: Option<usize>,
        uses: &[Application],
        slots: &[Id],
    ) {
        for bound in uses {
            let Some(&receiver) = slots.get(bound.slot) else {
                continue;
            };
            for (name, shape) in &bound.associated {
                let expected = shape.instance(graph, self, slots);
                if let Some(pos) = site {
                    let actual = self.associated_type(graph, pos, receiver, name);
                    graph.expect(pos, expected, actual);
                } else {
                    graph.associated.insert((receiver, name.clone()), expected);
                }
            }
            let actual = bound
                .args
                .iter()
                .map(|shape| shape.instance(graph, self, slots))
                .collect::<Vec<_>>();
            if let Some(pos) = site {
                for (i, &expected) in actual.iter().enumerate() {
                    let provided = graph.trait_argument(pos, receiver, &bound.name, i);
                    graph.expect(pos, expected, provided);
                }
            } else {
                graph
                    .arguments
                    .insert((receiver, bound.name.clone()), actual);
            }
        }
    }

    pub(super) fn read(&self, graph: &mut Graph, pos: usize, source: Id, access: &Read) -> Id {
        match access {
            Read::v_Associated(name) => self.associated_type(graph, pos, source, name),
            Read::v_Field(name) => self.record_field(graph, pos, source, name),
            #[cfg(rv_scanner)]
            Read::v_Argument(contract, i) => {
                use super::super::scanner::{rv_trait_projection, rv_TraitProjection as Projection};
                let bound = graph.arguments.get(&(source, contract.clone())).cloned().map(RvList::new);
                match rv_trait_projection(source, *i, bound, || {
                    let (owner, _) = graph.parts(source)?;
                    Some(self.implementations.get(owner)?.get(contract)?.signature.clone())
                }, |id| graph.parts(id).map(|(_, fields)| RvList::new(fields.to_vec()))) {
                    Projection::v_Known(id) => id,
                    Projection::v_Instantiate(shape, slots) => shape.instance(graph, self, slots.as_slice()),
                }
            }
            #[cfg(not(rv_scanner))]
            Read::v_Argument(contract, i) => {
                if let Some(args) = graph.arguments.get(&(source, contract.clone())) {
                    return args.get(*i as usize).copied().unwrap_or(UNKNOWN);
                }
                let Some((owner, _)) = graph.parts(source) else {
                    return UNKNOWN;
                };
                let Some(instance) = self
                    .implementations
                    .get(owner)
                    .and_then(|impls| impls.get(contract))
                else {
                    return UNKNOWN;
                };
                let slots = instance_slots(&instance.target, source, graph, instance.parameters);
                instance
                    .args
                    .get(*i as usize)
                    .map(|shape| shape.instance(graph, self, &slots))
                    .unwrap_or(UNKNOWN)
            }
        }
    }
}
