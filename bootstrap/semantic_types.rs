// SPDX-License-Identifier: GPL-3.0-only
//! Collect structural types directly from declaration tokens. The full
//! parser owns syntax diagnostics. Resolve local records and aliases after
//! discovering all declaration headers. Leave unknown host types opaque.
use super::inference::{Definition, Graph, Id, Projection, UNKNOWN};
use super::signatures;
use super::obligations::{bounds, Rules};
use std::collections::{HashMap, HashSet};

#[path = "closure_types.rs"]
mod closure_types;
pub(super) use closure_types::Inputs;
#[path = "standard_types.rs"]
mod standard;
#[path = "type_requirements.rs"]
mod type_requirements;
#[path = "trait_types.rs"]
mod trait_types;
#[cfg(rv_scanner)]
#[path = "shape_adapter.rs"]
mod shape_adapter;
#[path = "associated_types.rs"]
mod associated_types;
#[cfg(not(rv_scanner))]
pub(super) use type_requirements::ordered_key;
#[cfg(not(rv_scanner))]
#[path = "layout.rs"]
pub(super) mod layout;
#[cfg(rv_scanner)]
#[path = "layout_bindings.rs"]
pub(super) mod layout;
#[cfg(rv_scanner)]
pub(super) use standard::catalog_target;
pub(super) use standard::{action_arity, comparison_bound, explicit_parameters, operation_layout, operation_names, reference_layout};
#[cfg(not(target_arch = "wasm32"))]
pub(super) use standard::{editor_signatures, editor_types, sdk_package, standard_labels};
#[cfg(all(rv_scanner, not(target_arch = "wasm32")))]
pub(super) use standard::{editor_field_type, editor_signature_types};

// Source qualifications are local to one file. The standard catalog
// already spells its module paths in full.
type Imports = HashMap<String, String>;

#[cfg(rv_scanner)]
use super::scanner::rv_TypeShape as Shape;

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
#[derive(Default)]
enum Shape {
    #[default]
    v_Opaque,
    v_Infer,
    v_Scalar(&'static str),
    v_Length(String),
    v_Named(String, Vec<Shape>),
    v_Parameter(usize),
    v_Associated(usize, String),
    v_Composite(&'static str, Vec<Shape>),
}

// Resolve children first because each may append its own type arguments.
// Keep the common list, pair, result and array cases on the stack.
#[cfg(not(rv_scanner))]
enum Arguments {
    Empty,
    One(Id),
    Pair([Id; 2]),
    Many(Vec<Id>),
}

#[cfg(not(rv_scanner))]
impl std::ops::Deref for Arguments {
    type Target = [Id];

    fn deref(&self) -> &[Id] {
        match self {
            Self::Empty => &[],
            Self::One(id) => std::slice::from_ref(id),
            Self::Pair(ids) => ids,
            Self::Many(ids) => ids,
        }
    }
}

// Expose a borrowed argument slice to the graph without allocating a
// vector for the common unary, binary and ternary signatures.
#[cfg(rv_scanner)]
impl super::scanner::rv_InstanceParts {
    fn with_ids(&self, f: impl FnOnce(&[Id]) -> Id) -> Id {
        match self {
            Self::v_Empty => f(&[]),
            Self::v_One(a) => f(&[*a]),
            Self::v_Pair(a, b) => f(&[*a, *b]),
            Self::v_Triple(a, b, c) => f(&[*a, *b, *c]),
            Self::v_Many(ids) => f(ids.as_slice()),
        }
    }
}

// Independent seed for compiler/shapes.rv and compiler/trait_arguments.rv.
#[cfg(not(rv_scanner))]
impl Shape {
    fn read(words: &[String], names: &[&str], imports: Option<&Imports>) -> Self {
        let mut pos = 0;
        let result = Self::parse(words, &mut pos, names, imports, 0);
        if pos == words.len() {
            result.unwrap_or_default()
        } else {
            Self::v_Opaque
        }
    }

    fn parse(
        words: &[String],
        pos: &mut usize,
        names: &[&str],
        imports: Option<&Imports>,
        depth: usize,
    ) -> Option<Self> {
        if depth > 96 {
            return None;
        }
        let token = words.get(*pos)?.as_str();
        let name = token.strip_prefix("@#").unwrap_or(token);
        *pos += 1;
        if name != token && name.parse::<u32>().is_ok() {
            return Some(Self::v_Length(name.into()));
        }
        if name == "_" {
            return Some(Self::v_Infer);
        }
        if let Some(index) = names.iter().position(|&n| n == name) {
            if words.get(*pos).is_some_and(|w| w == ":") && words.get(*pos + 1).is_some_and(|w| w == ":") {
                let member = words.get(*pos + 2)?.clone();
                *pos += 3;
                return Some(Self::v_Associated(index, member));
            }
            return Some(Self::v_Parameter(index));
        }
        let mut record = None;
        let name = if words.get(*pos).is_some_and(|w| w == ".") {
            let member = words.get(*pos + 1)?;
            *pos += 2;
            let module = match imports {
                Some(modules) => modules.get(name).map(String::as_str),
                None => Some(name),
            };
            let Some(name) = module else {
                return Some(Self::v_Opaque);
            };
            match (name, member.as_str()) {
                ("error", "Error") => return Some(Self::v_Scalar("error.Error")),
                ("json", "Value") => return Some(Self::v_Scalar("json.Value")),
                ("iter", "Iter") => "iter.Iter",
                ("iter", "Mapper") => "iter.Mapper",
                ("iter", "Reducer") => "iter.Reducer",
                _ => {
                    let path = Some((name, member.as_str()));
                    let view = super::inference::VIEWS
                        .iter()
                        .find(|(view, _)| view.split_once('.') == path);
                    if let Some(&(view, item)) = view {
                        return Some(Self::v_Composite(view, vec![Self::v_Scalar(item)]));
                    }
                    record = standard::library_type(name, member);
                    record?.name.as_str()
                }
            }
        } else {
            name
        };
        const SCALARS: &[&str] = &[
            "int", "i64", "i8", "u8", "i16", "u16", "i32", "u32", "f32", "f64", "bool", "unit", "text", "bytes", "path", "Mount", "Space",
            "image", "model",
        ];
        if let Some(&atom) = SCALARS.iter().find(|&&atom| atom == name) {
            return Some(Self::v_Scalar(atom));
        }
        let (kind, end) = if name == "(" {
            ("tuple", ")")
        } else if name == "fn" {
            if words.get(*pos)? != "(" {
                return None;
            }
            *pos += 1;
            ("fn", ")")
        } else {
            if words.get(*pos).is_none_or(|w| w != "<") {
                return Some(match record {
                    Some(entry) => Self::v_Composite(&entry.name,
                        entry.defaults.iter().map(|&name| Self::v_Scalar(name)).collect()),
                    None => Self::v_Named(name.into(), vec![]),
                });
            }
            *pos += 1;
            (
                match name {
                    "iter.Iter" => "iter.Iter",
                    "iter.Mapper" => "iter.Mapper",
                    "iter.Reducer" => "iter.Reducer",
                    // Only the catalog uses this type. Preserve a user's
                    // declarations named Future in ordinary source files.
                    "Future" if imports.is_none() => "sdk.Future",
                    "array" => "array",
                    "list" => "list",
                    "box" => "box",
                    "set" => "set",
                    "map" => "map",
                    "map_key_view" => "map_key_view",
                    "map_value_view" => "map_value_view",
                    "option" => "option",
                    "result" => "result",
                    _ => record.map_or("", |entry| entry.name.as_str()),
                },
                ">",
            )
        };
        let mut parts = Vec::new();
        let mut comma = false;
        while words.get(*pos)? != end {
            if kind == "array" && parts.len() == 1 && words.get(*pos)?.parse::<u32>().is_ok() {
                parts.push(Self::v_Length(words[*pos].clone()));
                *pos += 1;
            } else {
                parts.push(Self::parse(words, pos, names, imports, depth + 1)?);
            }
            if words.get(*pos)? != "," {
                break;
            }
            comma = true;
            *pos += 1;
        }
        if words.get(*pos)? != end {
            return None;
        }
        *pos += 1;
        if kind.is_empty() {
            return Some(Self::v_Named(name.into(), parts));
        }
        if kind == "tuple" && !comma {
            return Some(parts.pop().unwrap_or(Self::v_Scalar("unit")));
        }
        if kind == "fn" {
            if words.get(*pos)? != "-" || words.get(*pos + 1)? != ">" {
                return None;
            }
            *pos += 2;
            parts.push(Self::parse(words, pos, names, imports, depth + 1)?);
        }
        if kind == "result" && parts.len() == 1 {
            parts.push(Self::v_Scalar("text"));
        }
        Some(Self::v_Composite(kind, parts))
    }
}

impl Shape {
    fn simple(&self) -> bool {
        matches!(self, Self::v_Scalar(_) | Self::v_Parameter(_))
    }

    fn leaf(&self, graph: &mut Graph, parameters: &[Id]) -> Option<Id> {
        Some(match self {
            Self::v_Opaque => UNKNOWN,
            Self::v_Infer => graph.fresh(),
            Self::v_Parameter(n) => parameters.get(*n as usize).copied().unwrap_or(UNKNOWN),
            Self::v_Scalar(name) => graph.atom(name),
            Self::v_Length(size) => graph.atom(size),
            _ => return None,
        })
    }

    #[cfg(rv_scanner)]
    fn composite(graph: &mut Graph, name: &str, parts: &[Id]) -> Id {
        if !matches!(name, "iter.Mapper" | "iter.Reducer") {
            return graph.term(name, parts);
        }
        super::scanner::rv_iterator_signature(name == "iter.Reducer", parts.len() as u64,
            |i| parts[i as usize]).map_or(UNKNOWN, |args| args.with_ids(|ids| graph.term("fn", ids)))
    }

    #[cfg(not(rv_scanner))]
    fn composite(graph: &mut Graph, name: &'static str, parts: &[Id]) -> Id {
        match (name, parts) {
            ("iter.Mapper", [_, _]) => graph.term("fn", parts),
            ("iter.Reducer", &[a, t]) => graph.term("fn", [a, t, a]),
            ("iter.Mapper" | "iter.Reducer", _) => UNKNOWN,
            _ => graph.term(name, parts),
        }
    }

    #[cfg(not(rv_scanner))]
    fn arguments(fields: &[Shape], mut resolve: impl FnMut(&Shape) -> Id) -> Arguments {
        match fields {
            [] => Arguments::Empty,
            [a] => Arguments::One(resolve(a)),
            [a, b] => Arguments::Pair([resolve(a), resolve(b)]),
            _ => Arguments::Many(fields.iter().map(resolve).collect()),
        }
    }

    // Hand RustV the outer shape and keep child references borrowed.
    // Only the graph callback can allocate a type ID or visit a child.
    #[cfg(rv_scanner)]
    fn instance(&self, graph: &mut Graph, model: &Model, parameters: &[Id]) -> Id {
        use super::scanner::{rv_instantiate_type, rv_InstanceSource as Source, rv_InstanceStep as Step};
        let mut fields: &[Self] = &[];
        let mut body: Option<(&str, &[Self])> = None;
        let source = match self {
            Self::v_Opaque => Source::v_Unknown,
            Self::v_Scalar(_) | Self::v_Length(_) => Source::v_Atom,
            Self::v_Infer => Source::v_Fresh,
            Self::v_Parameter(i) => Source::v_Parameter(*i as u64),
            Self::v_Associated(i, _) => Source::v_Associated(*i as u64),
            Self::v_Composite(_, args) => {
                fields = args.as_slice();
                Source::v_Fields(args.len() as u64)
            }
            Self::v_Named(name, args) => {
                fields = args.as_slice();
                if let Some((arity, template)) = model.aliases.get(name) {
                    if let Self::v_Composite(kind, parts) = template { body = Some((kind, parts.as_slice())); }
                    Source::v_Alias(*arity as u64, args.len() as u64, body.map(|(_, p)| p.len() as u64))
                } else if model.records.contains_key(name) || model.enums.contains(name) {
                    Source::v_Fields(args.len() as u64)
                } else {
                    Source::v_Unknown
                }
            }
        };
        rv_instantiate_type(source, parameters.len() as u64, |i| parameters[i as usize],
            |template, i| (if template { body.unwrap().1 } else { fields })[i as usize].simple(),
            |step| match step {
                Step::v_Atom => self.leaf(graph, &[]).unwrap(),
                Step::v_Fresh => graph.fresh(),
                Step::v_Project(source) => {
                    let Self::v_Associated(_, name) = self else { unreachable!() };
                    model.associated_type(graph, graph.projection_site, source, name)
                }
                Step::v_Resolve(i) => fields[i as usize].instance(graph, model, parameters),
                Step::v_Substitute(i, values) => values.with_ids(|ids| {
                    body.unwrap().1[i as usize].leaf(graph, ids).unwrap()
                }),
                Step::v_Construct(args) => args.with_ids(|ids| match (body, self) {
                    (Some((kind, _)), _) => Self::composite(graph, kind, ids),
                    (_, Self::v_Composite(kind, _)) => Self::composite(graph, kind, ids),
                    (_, Self::v_Named(name, _)) => graph.record(name, ids),
                    _ => unreachable!(),
                }),
                Step::v_Expand => self.expand(graph, model, parameters),
            })
    }

    #[cfg(not(rv_scanner))]
    // Syntax trees are limited to 96 levels. Only alias substitution can
    // exceed that depth, so plain signatures need no expansion stack.
    fn instance(&self, graph: &mut Graph, model: &Model, parameters: &[Id]) -> Id {
        if let Some(value) = self.leaf(graph, parameters) { return value; }
        let fields = match self {
            Self::v_Associated(index, name) => {
                let source = parameters.get(*index).copied().unwrap_or(UNKNOWN);
                return model.associated_type(graph, graph.projection_site, source, name);
            }
            Self::v_Composite(_, fields) => fields,
            Self::v_Named(name, fields) => {
                if let Some((arity, body)) = model.aliases.get(name) {
                    // A single layer of scalar types and parameter references
                    // cannot re-enter an alias or expand its input recursively.
                    // Keep deep or shared expansions on the budgeted worklist.
                    if *arity == fields.len() && fields.iter().all(Shape::simple) {
                        if let Self::v_Composite(name, args) = body {
                            if args.iter().all(Shape::simple) && args.len() < 32 {
                                let parts = Self::arguments(fields, |field| field.leaf(graph, parameters).unwrap());
                                let args = Self::arguments(args, |field| field.leaf(graph, &parts).unwrap());
                                return Self::composite(graph, name, &args);
                            }
                        }
                    }
                    return self.expand(graph, model, parameters);
                }
                if !model.records.contains_key(name) && !model.enums.contains(name) { return UNKNOWN; }
                fields
            }
            _ => unreachable!(),
        };
        let parts = Self::arguments(fields, |field| field.instance(graph, model, parameters));
        match self {
            Self::v_Composite(name, _) => Self::composite(graph, name, &parts),
            Self::v_Named(name, _) => graph.record(name, &parts),
            _ => unreachable!(),
        }
    }

    // Materialize aliases in postorder. The shared IDs preserve the meaning
    // of repeated parameters. An alias chain never consumes the host stack.
    #[cfg(rv_scanner)]
    fn expand<'a>(&'a self, graph: &mut Graph, model: &'a Model, parameters: &[Id]) -> Id {
        use super::scanner::{rv_expand_alias, rv_AliasAction as Action, rv_AliasShape as Node, RvList};
        if graph.expansion_limit.is_some() { return UNKNOWN; }
        // Handles keep graph and SDK type references local. Register fields
        // only when RustV visits a declaration, never by unrolling its body.
        let shapes = std::cell::RefCell::new(vec![self]);
        let expanded = rv_expand_alias(RvList::new(parameters.to_vec()), 65_536, |id| {
            let mut nodes = shapes.borrow_mut();
            let shape = nodes[id as usize];
            let first = nodes.len() as u64;
            match shape {
                Self::v_Parameter(slot) => Node::v_Parameter(*slot as u64),
                Self::v_Associated(slot, name) => Node::v_Projection(*slot as u64, name.clone()),
                Self::v_Named(name, fields) if model.aliases.contains_key(name) => {
                    let (arity, body) = &model.aliases[name];
                    nodes.extend(fields.as_slice());
                    let body_id = nodes.len() as u64;
                    nodes.push(body);
                    Node::v_Alias(name.clone(), *arity as u64, body_id, first, fields.len() as u64)
                }
                Self::v_Named(name, _) if !model.records.contains_key(name) && !model.enums.contains(name) =>
                    Node::v_Unknown,
                Self::v_Named(_, fields) | Self::v_Composite(_, fields) => {
                    nodes.extend(fields.as_slice());
                    Node::v_Fields(first, fields.len() as u64)
                }
                _ => Node::v_Leaf,
            }
        }, |action| match action {
            Action::v_Leaf(id) => shapes.borrow()[id as usize].leaf(graph, &[]),
            Action::v_Project(source, name) =>
                Some(model.associated_type(graph, graph.projection_site, source, &name)),
            Action::v_Build(id, parts) => Some(match shapes.borrow()[id as usize] {
                Self::v_Named(name, _) => graph.record(name, parts.as_slice()),
                Self::v_Composite(name, _) => Self::composite(graph, name, parts.as_slice()),
                _ => unreachable!(),
            }),
            Action::v_Load(name, args) => graph.expanded.get(&(name, args.into_vec())).copied(),
            Action::v_Save(name, args, value) => {
                graph.expanded.insert((name, args.into_vec()), value);
                None
            }
        });
        expanded.unwrap_or_else(|name| {
            graph.expansion_limit = Some(name);
            UNKNOWN
        })
    }

    #[cfg(not(rv_scanner))]
    fn expand(&self, graph: &mut Graph, model: &Model, parameters: &[Id]) -> Id {
        if graph.expansion_limit.is_some() { return UNKNOWN; }
        enum Step<'a> {
            Visit(&'a Shape),
            Apply(&'a Shape, usize),
            FinishAlias,
        }
        let mut work = vec![Step::Visit(self)];
        let mut aliases: Vec<(String, Vec<Id>)> = Vec::new();
        let mut active = HashSet::new();
        let mut values = Vec::new();
        // Charge only syntax reached through alias substitution. Explicit
        // tuple width is already bounded by the size of the source. Distinct
        // nested arguments, however, can double the work at each declaration.
        let mut budget = 65_536usize;
        while let Some(step) = work.pop() {
            let id = match step {
                Step::Visit(shape) => {
                    if !aliases.is_empty() {
                        if budget == 0 {
                            graph.expansion_limit = Some(aliases[0].0.clone());
                            return UNKNOWN;
                        }
                        budget -= 1;
                    }
                    let args = aliases.last().map_or(parameters, |(_, args)| args.as_slice());
                    if let Some(value) = shape.leaf(graph, args) {
                        values.push(value);
                        continue;
                    }
                    let fields = match shape {
                        Self::v_Associated(..) => {
                            values.push(shape.instance(graph, model, args));
                            continue;
                        }
                        Self::v_Named(name, _) if !model.aliases.contains_key(name)
                            && !model.records.contains_key(name) && !model.enums.contains(name) => {
                            values.push(UNKNOWN);
                            continue;
                        }
                        Self::v_Named(_, fields) | Self::v_Composite(_, fields) => fields,
                        _ => unreachable!(),
                    };
                    work.push(Step::Apply(shape, values.len()));
                    work.extend(fields.iter().rev().map(Step::Visit));
                    continue;
                }
                Step::Apply(Self::v_Named(name, _), start) => {
                    let parts = values.split_off(start);
                    if let Some((arity, body)) = model.aliases.get(name) {
                        if *arity != parts.len() || active.contains(name.as_str()) {
                            // Header validation reports arity and recursive aliases.
                            UNKNOWN
                        } else {
                            let key = (name.clone(), parts);
                            if let Some(&id) = graph.expanded.get(&key) {
                                id
                            } else {
                                active.insert(name.as_str());
                                aliases.push(key);
                                work.push(Step::FinishAlias);
                                work.push(Step::Visit(body));
                                continue;
                            }
                        }
                    } else {
                        graph.record(name, &parts)
                    }
                }
                Step::Apply(Self::v_Composite(name, _), start) => {
                    let id = Self::composite(graph, name, &values[start..]);
                    values.truncate(start);
                    id
                }
                Step::Apply(_, _) => unreachable!(),
                Step::FinishAlias => {
                    let key = aliases.pop().unwrap();
                    active.remove(key.0.as_str());
                    graph.expanded.insert(key, *values.last().unwrap());
                    continue;
                }
            };
            values.push(id);
        }
        values[0]
    }
}

#[derive(Default)]
struct Model {
    fields: super::record_rules::Records,
    layouts: Vec<layout::Site>,
    type_applications: HashMap<String, Vec<trait_types::Application>>,
    associated: HashMap<String, std::collections::BTreeMap<String, Vec<String>>>,
    implementations: HashMap<String, HashMap<String, trait_types::Instance>>,
    functions: HashMap<String, Declared>,
    records: HashMap<String, (String, Vec<String>)>,
    enums: HashSet<String>,
    variants: HashMap<String, Vec<String>>,
    aliases: HashMap<String, (usize, Shape)>,
    type_bounds: HashMap<String, (Definition, Vec<(usize, String)>)>,
    constrained_aliases: std::cell::OnceCell<HashSet<String>>,
}

impl Model {
    #[cfg(rv_scanner)]
    fn record_field(&self, graph: &mut Graph, pos: usize, id: Id, field: &str) -> Id {
        use super::scanner::{rv_field_access, rv_field_label, rv_unavailable_field, rv_FieldAccess as Access};
        let Some((name, parameters)) = graph.parts(id) else { return UNKNOWN };
        let parameter = graph.parameter_name(id);
        let record = self.records.get(name).filter(|_| parameter.is_none());
        let standard = if record.is_none() && parameter.is_none() { standard::fields(name) } else { None };
        let access = if let Some((_, labels)) = record {
            rv_field_access(
                name.into(), field.into(), true, labels.len() as u64,
                |i| labels[i as usize] == field, |i| labels[i as usize].clone(),
                |label| self.fields.hidden(name, &label),
            )
        } else if let Some(fields) = standard {
            let short = rv_field_label(field.into());
            rv_field_access(
                name.into(), field.into(), false, fields.len() as u64,
                |i| fields[i as usize].0 == short, |i| fields[i as usize].0.to_owned(),
                |_| false,
            )
        } else {
            if let Some(message) = rv_unavailable_field(
                parameter.unwrap_or(name).into(), field.into(), parameter.is_some(), self.enums.contains(name),
            ) {
                graph.note(pos, "E0609", message);
            }
            return UNKNOWN;
        };
        match access {
            Access::v_Index(i) => {
                let shape = if let Some((target, _)) = record {
                    self.functions.get(target).and_then(|header| header.params.get(i as usize))
                } else {
                    standard.and_then(|fields| fields.get(i as usize)).map(|(_, shape)| shape)
                };
                let Some(shape) = shape else { return UNKNOWN };
                let parameters = parameters.to_vec();
                shape.instance(graph, self, &parameters)
            }
            Access::v_Private(message) => {
                graph.note(pos, "E0616", message);
                UNKNOWN
            }
            Access::v_Missing(choices) => {
                let label = rv_field_label(field.into());
                let message = super::spelling::unknown("field", &label, choices.as_slice().iter().map(String::as_str));
                graph.note(pos, "E0609", message);
                UNKNOWN
            }
        }
    }

    #[cfg(not(rv_scanner))]
    fn record_field(&self, graph: &mut Graph, pos: usize, id: Id, field: &str) -> Id {
        let short = field.strip_prefix("p_").unwrap_or(field);
        if let Some(parameter) = graph.parameter_name(id) {
            graph.note(pos, "E0609", format!("type parameter {parameter} has no field {short}"));
            return UNKNOWN;
        }
        let Some((name, parameters)) = graph.parts(id) else {
            return UNKNOWN;
        };
        let Some((target, labels)) = self.records.get(name) else {
            let Some(fields) = standard::fields(name) else {
                // Leave host types open. Built-in values have no named fields,
                // and enums expose their payload only through a pattern.
                let hint = match name {
                    "box" => "access its contents with unbox first",
                    "option" | "result" => "match the value first",
                    _ if self.enums.contains(name) => "match a variant first",
                    "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "f32" | "f64" | "text" | "bytes" | "bool" | "unit"
                    | "path" | "array" | "list" | "map" | "set" | "tuple" | "fn" | "map_key_view"
                    | "map_value_view" => "",
                    _ => return UNKNOWN,
                };
                let mut message = format!("type {name} has no field {short}");
                if !hint.is_empty() {
                    message.push_str("\n  = ");
                    message.push_str(hint);
                }
                graph.note(pos, "E0609", message);
                return UNKNOWN;
            };
            let Some((_, shape)) = fields.iter().find(|(label, _)| *label == short) else {
                let message = super::spelling::unknown("field", short, fields.iter().map(|(name, _)| *name));
                graph.note(pos, "E0609", message);
                return UNKNOWN;
            };
            let parameters = parameters.to_vec();
            return shape.instance(graph, self, &parameters);
        };
        if self.fields.hidden(name, short) {
            graph.note(pos, "E0616", format!("field {short} of {name} is private"));
            return UNKNOWN;
        }
        let Some(index) = labels.iter().position(|label| label == field) else {
            let choices = labels.iter().filter_map(|label| label.strip_prefix("p_"))
                .filter(|label| !self.fields.hidden(name, label));
            let message = super::spelling::unknown("field", short, choices);
            graph.note(pos, "E0609", message);
            return UNKNOWN;
        };
        let Some(shape) = self
            .functions
            .get(target)
            .and_then(|header| header.params.get(index))
        else {
            return UNKNOWN;
        };
        let parameters = parameters.to_vec();
        shape.instance(graph, self, &parameters)
    }
}

#[derive(Default)]
pub(super) struct Interface {
    // A generic identity or subscript can yield a function. Its slots
    // become known only after earlier constraints have been solved.
    pub pending: Id,
    pub inputs: Vec<Id>,
    pub receiver: Id,
    pub output: Id,
    pub definition: Option<Definition>,
}

// Method variables occupy the explicit slots first. The enclosing
// implementation supplies the next slots and Self is always last.
struct Member {
    parameters: usize,
    receiver: Shape,
}

// Locations belong to declarations. Only the immutable type syntax can
// be shared. Generic variables are still created at each use.
struct Declared {
    definition: Definition,
    header: std::rc::Rc<Header>,
}

impl std::ops::Deref for Declared {
    type Target = Header;
    fn deref(&self) -> &Header { &self.header }
}

struct Header {
    lengths: Vec<usize>,
    parameter_names: Vec<String>,
    member: Option<Box<Member>>,
    variables: usize,
    applications: Vec<trait_types::Application>,
    bounds: Vec<(usize, String)>,
    params: Vec<Shape>,
    output: Shape,
}

struct PendingMethod {
    site: usize,
    stored: bool,
    receiver: Id,
    slots: Vec<Id>,
    function: Id,
}

#[derive(Default)]
pub(super) struct Types {
    model: Model,
    imports: Imports,
    sdk: HashSet<String>,
    pub opaque_imports: bool,
    active: HashMap<String, Id>,
    pending_methods: Vec<PendingMethod>,
    pub graph: Graph,
    pub discarded_results: Vec<usize>,
    pub rules: Rules,
    pub standalone: bool,
}

// Only take declared parameter names. A bound can contain other type
// names, including a trait imported from another module.
fn variables(words: &[String]) -> Vec<&str> {
    super::generics::names(words)
}

impl Types {
    // Called for both header discovery and body checking. Imports have
    // already passed through modules::bind. Leave the syntax and duplicate
    // name diagnostics to the parser and keep nonstandard paths opaque.
    #[cfg(rv_scanner)]
    pub fn begin_file(&mut self, words: &[String]) {
        self.imports.clear();
        self.sdk.clear();
        self.pending_methods.clear();
        let found = super::scanner::rv_declaration_imports(
            words.len() as u64, |i| words[i as usize].clone(), |name| standard::sdk_package(&name),
        );
        self.imports.extend(found.p_names.into_vec());
        self.sdk.extend(found.p_packages.into_vec());
        self.opaque_imports = found.p_opaque;
    }

    #[cfg(not(rv_scanner))]
    pub fn begin_file(&mut self, mut words: &[String]) {
        self.imports.clear();
        self.sdk.clear();
        self.pending_methods.clear();
        self.opaque_imports = false;
        while words.first().is_some_and(|word| word == "use") {
            let Some(end) = words.iter().position(|word| word == ";") else {
                break;
            };
            let statement = &words[1..end];
            words = &words[end + 1..];
            let (module, tail) = match statement {
                [kind, engine, tail @ ..] if kind == "lantern" && engine == "engine" => {
                    self.imports.insert("lantern".into(), "lantern".into());
                    ("engine", tail)
                }
                [kind, tail @ ..] if kind == "native" => ("native", tail),
                [kind, tail @ ..] if kind == "lantern" => ("lantern", tail),
                [kind, module, tail @ ..] if kind == "std" => (module.as_str(), tail),
                [kind, module, tail @ ..] if kind == "sdk" && standard::sdk_package(module) => {
                    self.sdk.insert(module.clone());
                    (module.as_str(), tail)
                }
                [kind, ..] if kind == "rust" || kind == "sdk" => {
                    self.opaque_imports = true;
                    continue;
                }
                _ => continue,
            };
            self.imports.insert(module.into(), module.into());
            if let [mark, alias] = tail {
                if mark == "as" {
                    self.imports.insert(alias.clone(), module.into());
                }
            }
        }
    }

    pub fn repeat(&mut self, previous: &str, target: &str, file: usize, offset: usize) -> bool {
        let Some(old) = self.model.functions.get(previous) else { return false };
        let header = old.header.clone();
        self.model.functions.insert(target.into(), Declared {
            definition: Definition { file, offset, kind: "function" },
            header,
        });
        true
    }

    #[cfg(rv_scanner)]
    pub fn declare(
        &mut self,
        target: &str,
        item: &[String],
        open: usize,
        owner: Option<(&[String], &[String])>,
        definition: (usize, usize),
    ) {
        use super::scanner::{rv_declaration_layout, rv_declaration_scope, rv_DeclaredOutput as Output, RvList};
        let Some(layout) = rv_declaration_layout(
            open as u64, item.len() as u64, owner.is_some(), super::declarations::punctuation(item),
            |i| item[i as usize].clone(),
            |close| RvList::new(signatures::parameters(item, open, close as usize).into_iter()
                .map(|p| (p.start as u64, p.name as u64)).collect()),
        ) else { return; };
        let local = &item[2..open];
        let outer = owner.map(|(params, _)| params);
        let scope = rv_declaration_scope(
            super::generics::read_header(local), outer.map(super::generics::read_header),
            |parent, i| (if parent { outer.unwrap() } else { local })[i as usize].clone(),
        );
        let names: Vec<_> = scope.p_names.as_slice().iter().map(String::as_str).collect();
        let read = |words: &[String]| Shape::read(words, &names, Some(&self.imports));
        let variables = scope.p_variables as usize;
        let member = owner.map(|(_, receiver)| Box::new(Member {
            parameters: scope.p_enclosing as usize,
            receiver: Shape::read(receiver, &names[..variables + scope.p_enclosing as usize], Some(&self.imports)),
        }));
        let applications = scope.p_applied.into_vec().into_iter().map(|(parent, slot, at)| {
            let words = if parent { outer.unwrap() } else { local };
            trait_types::application(words, slot as usize, at as usize, &names, &self.imports)
        }).collect();
        let params = layout.p_parameters.into_vec().into_iter()
            .map(|(start, end)| read(&item[start as usize..end as usize])).collect();
        let kind = if matches!(layout.p_output, Output::v_Record) { "record" }
            else if member.is_some() { "method" } else { "function" };
        let output = match layout.p_output {
            Output::v_Record => super::scanner::rv_declared_record(item[1].clone(), variables as u64),
            Output::v_Explicit(at) => read(&item[at as usize..]),
            Output::v_Unit => Shape::v_Scalar("unit".into()),
            Output::v_Opaque => Shape::v_Opaque,
        };
        self.model.functions.insert(target.into(), Declared {
            definition: Definition { file: definition.0, offset: definition.1, kind },
            header: std::rc::Rc::new(Header {
                lengths: scope.p_lengths.as_slice().iter().map(|&i| i as usize).collect(),
                parameter_names: scope.p_names.into_vec().into_iter().take(scope.p_visible as usize).collect(),
                variables,
                bounds: scope.p_bounds.into_vec().into_iter().map(|(i, name)| (i as usize, name)).collect(),
                applications,
                member,
                params,
                output,
            }),
        });
    }

    #[cfg(not(rv_scanner))]
    pub fn declare(
        &mut self,
        target: &str,
        item: &[String],
        open: usize,
        owner: Option<(&[String], &[String])>,
        definition: (usize, usize),
    ) {
        if open < 2 {
            return;
        }
        let mut level = 0usize;
        let Some(close) = (open..item.len()).find(|&i| {
            match item[i].as_str() {
                "(" => level += 1,
                ")" => level = level.saturating_sub(1),
                _ => (),
            }
            level == 0
        }) else {
            return;
        };
        // Share the same outer token walk for names, dimensions, bounds
        // and trait applications, including the implementation header.
        let words = &item[2..open];
        let own = super::generics::parameters(words);
        let mut names = own.names;
        let explicit = names.len();
        let mut lengths: Vec<_> = own.length.into_iter().collect();
        let mut requirements: Vec<_> = own.bounds.into_iter()
            .map(|(slot, _, name)| (slot, name.to_owned())).collect();
        let enclosing = owner.map(|(params, receiver)| {
            let outer = super::generics::parameters(params);
            if let Some(i) = outer.length { lengths.push(explicit + i); }
            requirements.extend(outer.bounds.into_iter().map(|(slot, _, name)| (explicit + slot, name.to_owned())));
            let parameters = outer.names.len();
            names.extend(outer.names);
            let receiver = Shape::read(receiver, &names, Some(&self.imports));
            names.push("Self");
            (params, outer.applied, Box::new(Member { parameters, receiver }))
        });
        let mut applications = trait_types::applied_bounds(words, &own.applied, &names, &self.imports, 0);
        let member = enclosing.map(|(params, applied, member)| {
            applications.extend(trait_types::applied_bounds(params, &applied, &names, &self.imports, explicit));
            member
        });
        let params = signatures::parameters(item, open, close)
            .into_iter()
            .skip(usize::from(owner.is_some() && signatures::receiver_width(&item[open + 1..]) != 0))
            .map(|param| {
                let words = &item[param.start..param.name];
                let words = if words.first().is_some_and(|s| s == "mut") {
                    &words[1..]
                } else {
                    words
                };
                Shape::read(words, &names, Some(&self.imports))
            })
            .collect();
        let output = if item[0] == "struct" {
            let arguments = (0..explicit).map(Shape::v_Parameter).collect();
            Shape::v_Named(item[1].clone(), arguments)
        } else {
            match &item[close + 1..] {
                [dash, more, words @ ..] if dash == "-" && more == ">" => {
                    Shape::read(words, &names, Some(&self.imports))
                }
                [] => Shape::v_Scalar("unit"),
                _ => Shape::v_Opaque,
            }
        };
        self.model.functions.insert(
            target.into(),
            Declared {
                definition: Definition {
                    file: definition.0,
                    offset: definition.1,
                    kind: if item[0] == "struct" {
                        "record"
                    } else if owner.is_some() {
                        "method"
                    } else {
                        "function"
                    },
                },
                header: std::rc::Rc::new(Header {
                    lengths,
                    parameter_names: names.into_iter().take_while(|&name| name != "Self").map(str::to_owned).collect(),
                    variables: explicit,
                    bounds: requirements,
                    applications,
                    member,
                    params,
                    output,
                }),
            },
        );
    }

    pub fn alias(&mut self, name: &str, parameters: &[String], target: &[String]) {
        let names: Vec<_> = parameters.iter().map(String::as_str).collect();
        self.model.aliases.insert(
            name.to_owned(),
            (
                names.len(),
                Shape::read(target, &names, Some(&self.imports)),
            ),
        );
    }

    pub fn records(&mut self) -> &mut super::record_rules::Records { &mut self.model.fields }

    #[cfg(rv_scanner)]
    pub fn construction(&mut self, pos: usize, target: &str) {
        if let Some(detail) = super::scanner::rv_construction_problem(
            target.into(), |key| self.model.fields.restricted(&key),
        ) {
            self.graph.note(pos, "E0451", detail);
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn construction(&mut self, pos: usize, target: &str) {
        if self.model.fields.restricted(target) {
            let name = &target[3..];
            self.graph.note(pos, "E0451", format!("cannot construct or update {name} outside its module because it has private fields\n  = use a public factory from the defining module"));
        }
    }

    #[cfg(rv_scanner)]
    pub fn pattern_field(&mut self, pos: usize, target: &str, field: &str) {
        if let Some(detail) = super::scanner::rv_pattern_problem(
            target.into(), field.into(), |key, label| self.model.fields.hidden(&key, &label),
        ) {
            self.graph.note(pos, "E0616", detail);
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn pattern_field(&mut self, pos: usize, target: &str, field: &str) {
        if let Some(name) = target.strip_prefix("rv_") {
            if self.model.fields.hidden(name, field) {
                self.graph.note(pos, "E0616", format!("field {field} of {name} is private"));
            }
        }
    }

    #[cfg(rv_scanner)]
    pub fn record(&mut self, item: &[String], fields: Vec<String>, definition: (usize, usize)) {
        let open = super::generics::after(item, 2);
        let Some((name, target)) = super::scanner::rv_record_constructor(
            open as u64, item.len() as u64, |i| item[i as usize].clone(),
        ) else { return; };
        self.declare(&target, item, open, None, definition);
        self.model.records.insert(name, (target, fields));
    }

    #[cfg(not(rv_scanner))]
    pub fn record(&mut self, item: &[String], fields: Vec<String>, definition: (usize, usize)) {
        let open = super::generics::after(item, 2);
        if item.get(open).is_none_or(|word| word != "(") {
            return;
        }
        let name = &item[1];
        let target = format!("rv_{name}");
        self.declare(&target, item, open, None, definition);
        self.model.records.insert(name.clone(), (target, fields));
    }

    // Each variant has its own parameters but returns the enclosing enum,
    // including for a unit variant with no payload to constrain a type slot.
    pub fn enumeration(
        &mut self,
        item: &[String],
        spans: &[super::symbols::Variant],
        words: &[String],
        file: usize,
        starts: &[usize],
    ) {
        let name = &item[1];
        let variables = variables(&item[2..]);
        self.model.enums.insert(name.clone());
        for span in spans {
            #[cfg(rv_scanner)]
            let (target, fields, params) = {
                use super::scanner::{rv_variant_header, RvList};
                let row = rv_variant_header(
                    name.clone(), span.name as u64, span.close as u64, |i| words[i as usize].clone(),
                    |open, close| RvList::new(signatures::parameters(words, open as usize, close as usize)
                        .into_iter().map(|p| (p.start as u64, p.name as u64, p.end as u64)).collect()),
                );
                let params = row.p_parameters.into_vec().into_iter().map(|(first, end)| {
                    Shape::read(&words[first as usize..end as usize], &variables, Some(&self.imports))
                }).collect();
                (row.p_target, row.p_labels.into_vec(), params)
            };
            #[cfg(not(rv_scanner))]
            let (target, fields, params) = {
                let target = format!("rv_{name}::v_{}", words[span.name]);
                let mut fields = Vec::new();
                let mut params = Vec::new();
                if span.close != span.name {
                    let open = span.name + 1;
                    let named = words[open] == "{";
                    for field in signatures::parameters(words, open, span.close) {
                        let end = if named {
                            fields.push(format!("p_{}", words[field.name]));
                            field.name
                        } else {
                            field.end
                        };
                        params.push(Shape::read(
                            &words[field.start..end],
                            &variables,
                            Some(&self.imports),
                        ));
                    }
                }
                (target, fields, params)
            };
            #[cfg(rv_scanner)]
            let output = super::scanner::rv_declared_record(name.clone(), variables.len() as u64);
            #[cfg(not(rv_scanner))]
            let output = Shape::v_Named(name.clone(), (0..variables.len()).map(Shape::v_Parameter).collect());
            self.model.variants.insert(target.clone(), fields);
            self.model.functions.insert(
                target,
                Declared {
                    definition: Definition { file, offset: starts[span.name], kind: "variant" },
                    header: std::rc::Rc::new(Header {
                        lengths: vec![],
                        parameter_names: vec![],
                        variables: variables.len(),
                        bounds: bounds(&item[2..]),
                        applications: trait_types::applications(&item[2..], &variables, &self.imports, 0),
                        member: None,
                        params,
                        output,
                    }),
                },
            );
        }
    }

    // Lend the outer shape and one level of tuple fields to the call
    // planner. Do not recursively expand aliases or recursive records.
    pub fn scalar_signature(&self, target: &str) -> bool {
        let Some(header) = self.model.functions.get(target) else { return false };
        #[cfg(rv_scanner)]
        {
            use super::scanner::{rv_scalar_signature, RvList};
            let bounds = RvList::new(header.bounds.iter()
                .map(|(index, name)| (*index as u64, name.clone())).collect());
            rv_scalar_signature(
                target.into(), header.member.is_some(), header.variables as u64, bounds,
                header.params.len() as u64 + 1, |i, part| {
                    let root = header.params.get(i as usize).unwrap_or(&header.output);
                    super::scanner::rv_signature_part(root.clone(), part)
                },
            )
        }
        #[cfg(not(rv_scanner))]
        {
            if target == "rv_main" || header.member.is_some() { return false; }
            if header.variables != 0 {
                let numeric = header.bounds.iter().filter_map(|(slot, bound)| {
                    (*slot < header.variables && matches!(bound.as_str(),
                        "integer" | "float" | "number" | "signed")).then_some(*slot)
                }).collect::<HashSet<_>>();
                if numeric.len() != header.variables { return false; }
            }
            let leaf = |shape: &Shape| match shape {
                Shape::v_Scalar("int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32"
                    | "bool" | "f32" | "f64" | "unit") => true,
                Shape::v_Parameter(i) => *i < header.variables,
                _ => false,
            };
            header.params.iter().chain([&header.output]).all(|shape| match shape {
                Shape::v_Composite("tuple", fields) => fields.len() <= 8 && fields.iter().all(leaf),
                _ => leaf(shape),
            })
        }
    }

    pub fn has_field(&self, field: &str) -> bool {
        let label = format!("p_{field}");
        self.model
            .records
            .values()
            .any(|(_, fields)| fields.contains(&label))
    }

    pub fn has_standard_field(&self, receiver: Id, label: &str) -> bool {
        self.graph.parts(receiver)
            .and_then(|(name, _)| standard::fields(name))
            .is_some_and(|fields| fields.iter().any(|(field, _)| *field == label))
    }

    // All local headers are available before parsing bodies. Keep this
    // check on the type token, even for a positional variant whose payload
    // diagnostics belong on the later variant name.
    #[cfg(rv_scanner)]
    pub fn constructor_owner(&mut self, pos: usize, target: &str, variant: bool) {
        use super::scanner::{rv_constructor_problem, RvList};
        let model = &self.model;
        let issue = rv_constructor_problem(
            target.into(), variant,
            |name| model.records.contains_key(&name) || model.enums.contains(&name) || model.aliases.contains_key(&name),
            |enumeration| RvList::new(if enumeration {
                model.enums.iter().cloned().collect()
            } else {
                model.records.keys().cloned().collect()
            }),
            |name, choices| super::spelling::unknown("type", &name, choices.as_slice().iter().map(String::as_str)),
        );
        if let Some(detail) = issue { self.graph.note(pos, "E0412", detail); }
    }

    #[cfg(not(rv_scanner))]
    pub fn constructor_owner(&mut self, pos: usize, target: &str, variant: bool) {
        let Some(name) = target.strip_prefix("rv_") else { return };
        if self.model.records.contains_key(name) || self.model.enums.contains(name)
            || self.model.aliases.contains_key(name)
        {
            return;
        }
        let choices = self.model.enums.iter().filter(|_| variant)
            .chain(self.model.records.keys().filter(|_| !variant))
            .map(String::as_str).filter(|s| !s.starts_with("__rv_local_"));
        self.graph.note(pos, "E0412", super::spelling::unknown("type", name, choices));
    }

    pub fn constructor_fields(&self, target: &str) -> Option<&[String]> {
        let name = target.strip_prefix("rv_")?;
        self.model
            .records
            .get(name)
            .map(|(_, fields)| fields.as_slice())
            .or_else(|| self.model.variants.get(target).map(Vec::as_slice))
    }

    #[cfg(rv_scanner)]
    pub fn field(&mut self, pos: usize, id: Id, field: &str) -> Id {
        use super::scanner::{rv_field_route, rv_FieldRoute as Route};
        match rv_field_route(field.into(), matches!(self.graph.parts(id), Some(("?", _)))) {
            Route::v_Tuple => self.graph.tuple_field(pos, id, field),
            Route::v_Deferred => self.graph.defer_field(pos, id, field),
            Route::v_Named => self.model.record_field(&mut self.graph, pos, id, field),
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn field(&mut self, pos: usize, id: Id, field: &str) -> Id {
        if !field.starts_with("p_") {
            return self.graph.tuple_field(pos, id, field);
        }
        if matches!(self.graph.parts(id), Some(("?", _))) {
            return self.graph.defer_field(pos, id, field);
        }
        self.model.record_field(&mut self.graph, pos, id, field)
    }

    fn resolve(&mut self, value: Id, links: &mut Option<Vec<Id>>) -> Id {
        if !matches!(self.graph.parts(value), Some(("?", _))) { return value; }
        let links = links.get_or_insert_with(|| self.graph.inferred(|graph, pos, id, field| {
            self.model.read(graph, pos, id, field)
        }));
        super::inference::root(links, value)
    }

    pub fn resolved(&mut self, value: Id) -> Id {
        self.resolve(value, &mut None)
    }

    pub fn iterator_method(&mut self, target: &str, site: usize, receiver: Id, synchronous: bool)
        -> Result<(Id, super::ir::MethodPlan), String> {
        #[cfg(rv_scanner)]
        super::scanner::rv_implicit_iterator(self.model.functions.get(target).map(|header| {
            (header.variables as u64, header.params.len() as u64)
        }))?;
        #[cfg(not(rv_scanner))]
        {
            let header = self.model.functions.get(target).ok_or("missing iterator method")?;
            if header.variables != 0 || !header.params.is_empty() {
                return Err("implicit iteration needs fn iter(self) without extra parameters or type arguments".into());
            }
        }
        let mut instance = self.method_signature(target, site, &[], receiver);
        let value = super::ir::Value { token: site, ty: receiver };
        let method = super::ir::Method::new(site, value, &mut instance, 0, false);
        let call = method.start(&mut self.graph);
        let output = self.resolved(call.result.ty);
        #[cfg(rv_scanner)]
        {
            let kind = self.graph.parts(output).map(|(name, _)| name);
            super::scanner::rv_iterator_result(
                self.graph.parameter_name(output).or(kind).map(str::to_owned),
                kind.is_some_and(super::inference::iterable),
            )?;
        }
        #[cfg(not(rv_scanner))]
        if let Some((name, _)) = self.graph.parts(output) {
            if !super::inference::iterable(name) {
                let name = self.graph.parameter_name(output).unwrap_or(name);
                return Err(format!("iter(self) must return a collection or iterator, found `{name}`"));
            }
        } else {
            return Err("iter(self) must return a collection or iterator".into());
        }
        Ok((output, method.check(0, false, false, synchronous).unwrap()))
    }

    // An unannotated closure may only acquire its receiver type at a
    // later call. Project the inputs and output from an unknown function
    // until we can instantiate the right method on that receiver.
    pub fn deferred_method(&mut self, site: usize, receiver: Id, slots: Vec<Id>, stored: bool) -> Interface {
        let function = self.graph.fresh();
        self.pending_methods.push(PendingMethod { site, receiver, slots, function, stored });
        self.callable(site, function)
    }

    // A bound on the receiver alone cannot make an opaque trait future
    // Send. The declaring trait must require the same of all implementations.
    #[cfg(rv_scanner)]
    pub fn stored_method(&mut self, target: &str, site: usize, receiver: Id) {
        let parameter = self.graph.parameter_name(receiver).is_some();
        if let Some(title) = super::scanner::rv_stored_future(target.into(), parameter, |owner| {
            self.rules.parents.guarantees(&owner).any(|bound| bound == "send")
        }) {
            self.graph.note(site, "E0277", title);
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn stored_method(&mut self, target: &str, site: usize, receiver: Id) {
        if self.graph.parameter_name(receiver).is_none() { return; }
        let Some((owner, method)) = target.strip_prefix('@').and_then(|s| s.rsplit_once('.')) else { return };
        if !self.rules.parents.guarantees(owner).any(|b| b == "send") {
            self.graph.note(site, "E0277", format!(
                "method {method} in a stored function needs a sendable future. Declare `trait {owner}: send`"));
        }
    }

    #[cfg(rv_scanner)]
    fn finish_methods(&mut self, words: &[String], receivers: super::methods::ReceiverCheck<'_>) {
        use super::scanner::{rv_pending_methods, rv_MethodStatus as Status, rv_MethodTask as Task};
        let pending = std::mem::take(&mut self.pending_methods);
        let mut links = None;
        rv_pending_methods(pending.len() as u64, |task| {
            match task {
                Task::v_Begin => links = None,
                Task::v_Lookup(index) => {
                    let call = &pending[index as usize];
                    let id = self.resolve(call.receiver, &mut links);
                    let Some((ty, _)) = self.graph.parts(id) else { return Status::v_Done };
                    if ty == "?" { return Status::v_Waiting; }
                    return match receivers.resolve(&words[call.site], ty,
                        self.graph.parameter_name(id), self.graph.parameter_bounds(id)) {
                        Ok(target) => Status::v_Ready(id, target),
                        Err(title) => Status::v_Failed(title),
                    };
                }
                Task::v_Bind(index, id, target) => {
                    let call = &pending[index as usize];
                    if call.stored { self.stored_method(&target, call.site, id); }
                    let signature = self.specialize(&target, Some(call.site), &call.slots, id);
                    let mut parts = signature.inputs;
                    parts.push(signature.output);
                    let function = self.graph.term("fn", parts);
                    self.graph.expect(call.site, call.function, function);
                }
                Task::v_Report(index, title) => self.graph.note(pending[index as usize].site, "E0599", title),
            }
            Status::v_Done
        });
    }

    #[cfg(not(rv_scanner))]
    fn finish_methods(&mut self, words: &[String], receivers: super::methods::ReceiverCheck<'_>) {
        let mut pending = std::mem::take(&mut self.pending_methods);
        while !pending.is_empty() {
            // A method's result can be the receiver of another call.
            // Share one constraint solution until the next pass.
            let mut links = None;
            let before = pending.len();
            pending.retain(|call| {
                let id = self.resolve(call.receiver, &mut links);
                let Some((ty, _)) = self.graph.parts(id) else { return false };
                if ty == "?" { return true; }
                let target = receivers.resolve(&words[call.site], ty,
                    self.graph.parameter_name(id), self.graph.parameter_bounds(id));
                match target {
                    Ok(target) => {
                        if call.stored { self.stored_method(&target, call.site, id); }
                        let signature = self.specialize(&target, Some(call.site), &call.slots, id);
                        let mut parts = signature.inputs;
                        parts.push(signature.output);
                        let function = self.graph.term("fn", parts);
                        self.graph.expect(call.site, call.function, function);
                    }
                    Err(title) => self.graph.note(call.site, "E0599", title),
                }
                false
            });
            if pending.len() == before { break; }
        }
    }

    pub fn finish(&mut self, words: &[String], starts: &[usize], types: Option<&mut super::inference::LocalTypes>,
        inputs: Option<&mut Inputs>, receivers: super::methods::ReceiverCheck<'_>) -> Vec<super::inference::Issue> {
        self.active.clear();
        self.finish_methods(words, receivers);
        if self.graph.has_bounds() {
            // Alias and record declarations are complete at this point.
            // Generate templates in declaration order for reproducible IDs.
            let mut implementations: Vec<_> = self.model.implementations.iter().collect();
            implementations.sort_unstable_by_key(|(name, _)| *name);
            for (owner, traits) in implementations {
                let mut ordered: Vec<_> = traits.iter().collect();
                ordered.sort_unstable_by_key(|(name, _)| *name);
                for (name, instance) in ordered {
                    let variables = (0..instance.parameters).map(|_| self.graph.fresh()).collect::<Vec<_>>();
                    let target = instance.target.instance(&mut self.graph, &self.model, &variables);
                    self.graph.instances.entry(owner.clone()).or_default().insert(name.clone(),
                        super::obligations::Pattern { target, variables });
                }
            }
        }
        let graph = std::mem::take(&mut self.graph);
        graph.finish(words, starts, types, &self.rules, |graph, pos, id, field| {
            self.model.read(graph, pos, id, field)
        }, |graph, links| {
            if let Some(inputs) = inputs { inputs.resolve(&self.model, graph, links); }
            if graph.discarded.is_some() {
                self.discarded_results = graph.discarded_results(links);
            }
        })
    }

    // A generic result or an alias can also be instantiated with a function.
    #[cfg(rv_scanner)]
    pub fn may_return_function(&self, target: &str) -> bool {
        self.model.functions.get(target).is_some_and(|header| {
            super::scanner::rv_possible_callback(header.output.clone(), |name| {
                self.model.records.contains_key(&name) || self.model.enums.contains(&name)
            })
        })
    }

    #[cfg(not(rv_scanner))]
    pub fn may_return_function(&self, target: &str) -> bool {
        self.model
            .functions
            .get(target)
            .is_some_and(|header| match &header.output {
                Shape::v_Named(name, _) => {
                    !self.model.records.contains_key(name) && !self.model.enums.contains(name)
                }
                Shape::v_Opaque | Shape::v_Parameter(_) | Shape::v_Associated(..) | Shape::v_Composite("fn", _) => true,
                _ => false,
            })
    }

    // The final argument of a function term is its result, even when
    // the parameter list is empty. Each reference gets fresh generics.
    #[cfg(rv_scanner)]
    pub fn function_reference(&mut self, target: &str, first: usize, end: usize, slots: &[Id]) -> Id {
        let parts = super::scanner::rv_reference_parts(
            self.model.functions.contains_key(target), || standard::header(target).is_some(),
            || {
                self.construction(first, target);
                let signature = self.bind_signature(target, Some(first), slots, UNKNOWN, true);
                (super::scanner::RvList::new(signature.inputs), signature.output)
            },
        );
        let Some(parts) = parts else { return UNKNOWN };
        let id = self.graph.term("fn", parts.as_slice());
        self.graph.remember(first, end, id);
        id
    }

    #[cfg(not(rv_scanner))]
    pub fn function_reference(&mut self, target: &str, first: usize, end: usize, slots: &[Id]) -> Id {
        if !self.model.functions.contains_key(target) && standard::header(target).is_none() {
            return UNKNOWN;
        }
        self.construction(first, target);
        let signature = self.bind_signature(target, Some(first), slots, UNKNOWN, true);
        let mut parts = signature.inputs;
        parts.push(signature.output);
        let id = self.graph.term("fn", parts);
        self.graph.remember(first, end, id);
        id
    }

    #[cfg(rv_scanner)]
    pub fn callable(&mut self, pos: usize, id: Id) -> Interface {
        let (kind, parts) = self.graph.callable_parts(id);
        let (inputs, output, pending) = super::scanner::rv_callable_slots(
            kind, id, parts, |source| self.graph.project(pos, source, Projection::v_Output),
        );
        Interface { inputs: inputs.into_vec(), output, pending, ..Interface::default() }
    }

    #[cfg(not(rv_scanner))]
    pub fn callable(&mut self, pos: usize, id: Id) -> Interface {
        match self.graph.parts(id) {
            Some(("fn", [inputs @ .., output])) => Interface {
                inputs: inputs.to_vec(),
                output: *output,
                ..Interface::default()
            },
            Some(("?", _)) => Interface {
                pending: id,
                output: self.graph.project(pos, id, Projection::Output),
                ..Interface::default()
            },
            _ => Interface::default(),
        }
    }

    #[cfg(rv_scanner)]
    pub fn input(&mut self, signature: &Interface, pos: usize, index: usize) -> Id {
        super::scanner::rv_callable_parameter(
            signature.pending, index as u64, signature.inputs.len() as u64,
            |i| signature.inputs[i as usize],
            |source, i| self.graph.project(pos, source, Projection::v_Input(i)),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn input(&mut self, signature: &Interface, pos: usize, index: usize) -> Id {
        if signature.pending != UNKNOWN {
            return self
                .graph
                .project(pos, signature.pending, Projection::Input(index));
        }
        signature.inputs.get(index).copied().unwrap_or(UNKNOWN)
    }

    pub fn clear_parameters(&mut self) {
        self.active.clear();
    }

    pub fn annotation(
        &mut self,
        words: &[String],
        parameters: &std::collections::BTreeSet<String>,
    ) -> Id {
        let names: Vec<_> = parameters.iter().map(String::as_str).collect();
        let slots: Vec<_> = names.iter().map(|name| self.active.get(*name).copied().unwrap_or(UNKNOWN)).collect();
        Shape::read(words, &names, Some(&self.imports)).instance(&mut self.graph, &self.model, &slots)
    }

    #[cfg(rv_scanner)]
    pub fn signature_problem(
        &self, owner: &str, contract: &str, method: &str, labels: &[String],
    ) -> Option<String> {
        use super::scanner::{rv_contract_plan, rv_contract_problem, rv_ContractHeader, RvList};
        let find = |name| self.model.functions.get(&super::methods::key(name, method));
        let want = find(contract)?;
        let have = find(owner)?;
        let describe = |header: &Header| rv_ContractHeader {
            p_variables: header.variables as u64,
            p_inputs: header.params.len() as u64,
            p_bounds: RvList::new(header.bounds.iter()
                .map(|(slot, name)| (*slot as u64, name.clone())).collect()),
        };
        let plan = match rv_contract_plan(contract.into(), method.into(), describe(want), describe(have),
            have.member.as_ref().map(|member| member.parameters as u64)) {
            Err(message) => return Some(message),
            Ok(plan) => plan?,
        };
        let member = have.member.as_ref()?;
        let mut graph = Graph::default();
        let mut atoms = |names: &RvList<String>| names.as_slice().iter()
            .map(|name| graph.atom(name)).collect::<Vec<_>>();
        let shared = atoms(&plan.p_shared);
        let parameters = atoms(&plan.p_owner);
        let slots = [shared.as_slice(), parameters.as_slice()].concat();
        let this = member.receiver.instance(&mut graph, &self.model, &slots);
        let arguments = self.model.implementations.get(owner).and_then(|set| set.get(contract))
            .into_iter().flat_map(|instance| &instance.args)
            .map(|arg| arg.instance(&mut graph, &self.model, &parameters)).collect();
        rv_contract_problem(plan, RvList::new(labels.to_vec()), RvList::new(shared),
            RvList::new(parameters), RvList::new(arguments), this,
            |i, output, required, supplied| {
                let position = |header: &Header, slots: &RvList<Id>, graph: &mut Graph| {
                    let ty = if output { &header.output } else { &header.params[i as usize] };
                    ty.instance(graph, &self.model, slots.as_slice())
                };
                let expected = position(want, &required, &mut graph);
                let actual = position(have, &supplied, &mut graph);
                graph.mismatch(expected, actual)
            })
    }

    #[cfg(not(rv_scanner))]
    pub fn signature_problem(
        &self, owner: &str, contract: &str, method: &str, labels: &[String],
    ) -> Option<String> {
        let find = |name| self.model.functions.get(&super::methods::key(name, method));
        let want = find(contract)?;
        let have = find(owner)?;
        let label = format!("method {contract}.{method}");
        if want.variables != have.variables {
            return Some(format!("{label} expects {} type parameters, got {}", want.variables, have.variables));
        }
        // Rename type parameters by position. An implementation can spell
        // them differently and can use the concrete type in place of Self.
        let member = have.member.as_ref()?;
        let mut graph = Graph::default();
        let mut required: Vec<_> = (0..want.variables).map(|i| graph.atom(&format!("T{i}"))).collect();
        let mut supplied = required.clone();
        supplied.extend((0..member.parameters).map(|i| graph.atom(&format!("V{i}"))));
        let this = member.receiver.instance(&mut graph, &self.model, &supplied);
        if let Some(instance) = self.model.implementations.get(owner).and_then(|set| set.get(contract)) {
            required.extend(instance.args.iter().map(|arg|
                arg.instance(&mut graph, &self.model, &supplied[have.variables..])));
        }
        required.push(this);
        supplied.push(this);
        let signature = |header: &Header| {
            let mut bounds: Vec<_> = header.bounds.iter().filter(|(i, _)| *i < header.variables)
                .map(|(i, name)| (*i, name.clone())).collect();
            bounds.sort();
            bounds
        };
        if signature(want) != signature(have) {
            return Some(format!("{label} has different generic bounds from the trait"));
        }
        let inputs = want.params.iter().zip(&have.params);
        for (index, (a, b)) in inputs.chain(std::iter::once((&want.output, &have.output))).enumerate() {
            let expected = a.instance(&mut graph, &self.model, &required);
            let actual = b.instance(&mut graph, &self.model, &supplied);
            if let Some((expected, actual)) = graph.mismatch(expected, actual) {
                let where_ = match labels.get(index) {
                    Some(name) => format!("parameter {name}"),
                    None => "return type".to_owned(),
                };
                return Some(format!("{label} {where_} expects `{expected}`, found `{actual}`"));
            }
        }
        None
    }

    pub fn sdk_package(&self, name: &str) -> bool {
        self.sdk.contains(name)
    }

    fn sdk_call<'a>(&self, target: &'a str) -> Option<(&'a str, &'a str)> {
        let (module, item) = target.strip_prefix("::")?.split_once("::")?;
        self.sdk_package(module).then_some((module, item))
    }

    pub fn operation_labels(&self, target: &str) -> Option<&'static [String]> {
        if let Some((module, item)) = self.sdk_call(target).or_else(|| super::modules::interface_item(target)) {
            return standard::standard_labels(&format!("{module}.{item}"));
        }
        standard::operation_labels(target)
    }

    pub fn check_call(&self, target: &str, count: usize) -> super::Result<()> {
        if let Some((module, item)) = self.sdk_call(target) {
            return standard::check_sdk_call(module, item, count);
        }
        if !self.standalone || self.model.functions.contains_key(target) {
            return Ok(());
        }
        standard::check_call(target, count, self.model.functions.keys().filter_map(|k| k.strip_prefix("rv_")))
    }

    pub fn interface(&mut self, target: &str, site: Option<usize>) -> Interface {
        self.instantiate(target, site, &[])
    }

    pub fn instantiate(&mut self, target: &str, site: Option<usize>, slots: &[Id]) -> Interface {
        self.specialize(target, site, slots, UNKNOWN)
    }

    pub fn specialize(&mut self, target: &str, site: Option<usize>, slots: &[Id], receiver: Id) -> Interface {
        let signature = self.bind_signature(target, site, slots, receiver, false);
        if let Some(pos) = site {
            if signature.receiver != UNKNOWN && signature.receiver != receiver {
                self.graph.expect(pos, signature.receiver, receiver);
            }
        }
        signature
    }

    // Stream the receiver edge through the typed method instruction. An
    // implicit iterator or a delayed projection still binds directly above.
    pub fn length_slot(&self, target: &str) -> Option<usize> {
        let header = self.model.functions.get(target)?;
        header.lengths.first().copied().filter(|slot| *slot < header.variables)
    }

    pub fn method_signature(&mut self, target: &str, site: usize, slots: &[Id], receiver: Id) -> Interface {
        self.bind_signature(target, Some(site), slots, receiver, false)
    }

    fn bind_signature(
        &mut self, target: &str, site: Option<usize>, slots: &[Id], receiver: Id, reference: bool,
    ) -> Interface {
        let declared = self.model.functions.get(target);
        let definition = declared.map(|entry| entry.definition);
        let header = declared.map(|entry| entry.header.as_ref())
            .or_else(|| site.and_then(|_| match self.sdk_call(target) {
                Some((module, item)) => standard::sdk_header(module, item),
                None => standard::header(target),
            }));
        let Some(header) = header else {
            if let Some(pos) = site {
                if let Some(message) = standard::misspelling(target) {
                    self.graph.note(pos, "E0425", message);
                }
            }
            return Interface::default();
        };
        // Non-generic functions have neither slots nor a receiver to bind.
        #[cfg(rv_scanner)]
        let (variables, this) = if header.member.is_none() && header.variables == 0 &&
            (site.is_some() || header.parameter_names.is_empty()) {
            (Vec::new(), UNKNOWN)
        } else {
            use super::scanner::{rv_signature_slots, rv_SlotMember, rv_SlotRequest as Request, RvList};
            let call = site.is_some();
            let method = header.member.as_ref().map(|member| rv_SlotMember {
                p_parameters: member.parameters as u64,
                p_opaque: matches!(member.receiver, Shape::v_Opaque),
            });
            let plan = rv_signature_slots(
                if method.is_some() { target.to_owned() } else { String::new() },
                call, header.variables as u64,
                RvList::new(if call { Vec::new() } else { header.parameter_names.clone() }),
                RvList::new(if call { Vec::new() } else { header.lengths.iter().map(|n| *n as u64).collect() }),
                RvList::new(if call { Vec::new() } else { header.bounds.iter()
                    .map(|(index, name)| (*index as u64, name.clone())).collect() }),
                method, RvList::new(slots.to_vec()), receiver, |request| match request {
                    Request::v_Fresh => self.graph.fresh(),
                    Request::v_Parameter(name, bounds) =>
                        self.model.bind_parameter(&mut self.graph, &self.rules, &mut self.active, name, bounds.into_vec()),
                    Request::v_TraitArgument(contract, i) =>
                        self.graph.trait_argument(site.unwrap(), receiver, &contract, i as usize),
                    Request::v_Receiver(ids) => header.member.as_ref().unwrap().receiver
                        .instance(&mut self.graph, &self.model, ids.as_slice()),
                    Request::v_TraitSelf(contract, ids) => {
                        let id = self.graph.parameter("Self", vec![contract.clone()]);
                        self.model.install_members(&mut self.graph, &self.rules, id, "Self", std::slice::from_ref(&contract));
                        if header.member.as_ref().unwrap().parameters != 0 {
                            self.graph.arguments.insert((id, contract), ids.into_vec());
                        }
                        id
                    }
                    Request::v_Activate(id) => { self.active.insert("Self".into(), id); id }
                    Request::v_Arity(issue) => { self.graph.note(site.unwrap(), "E0107", issue); UNKNOWN }
                },
            );
            (plan.p_variables.into_vec(), plan.p_receiver)
        };
        #[cfg(not(rv_scanner))]
        let (variables, this) = {
            // A generic body must be valid for every T. Only a call introduces
            // fresh variables. Never bind a declaration to its first use.
            let mut variables = if site.is_some() {
                (0..header.variables)
                    .map(|i| {
                        slots
                            .get(i)
                            .copied()
                            .filter(|id| *id != UNKNOWN)
                            .unwrap_or_else(|| self.graph.fresh())
                    })
                    .collect::<Vec<_>>()
            } else {
                header.parameter_names.iter().enumerate().map(|(index, name)| {
                    let bounds = header.bounds.iter().filter(|(i, _)| *i == index)
                        .map(|(_, bound)| bound.clone()).collect();
                    let id = self.graph.parameter(name, if header.lengths.contains(&index) {
                        super::generics::length_bounds()
                    } else { bounds });
                    if !self.model.associated.is_empty() {
                        let bounds = self.graph.parameter_bounds(id).to_vec();
                        self.model.install_members(&mut self.graph, &self.rules, id, name, &bounds);
                    }
                    self.active.insert(name.clone(), id);
                    id
                }).collect()
            };
            let mut this = UNKNOWN;
            if let Some(member) = &header.member {
                if let Some(pos) = site {
                    if !slots.is_empty() {
                        let name = target.rsplit('.').next().unwrap_or(target);
                        if let Err(issue) = super::declarations::check_arity(name, header.variables, slots.len()) {
                            self.graph.note(pos, "E0107", format!("method {issue}"));
                        }
                    }
                    if matches!(member.receiver, Shape::v_Opaque) && member.parameters > 0 {
                        let contract = target.trim_start_matches('@').split('.').next().unwrap();
                        variables.extend((0..member.parameters).map(|i|
                            self.graph.trait_argument(pos, receiver, contract, i)));
                    } else {
                        variables.extend((0..member.parameters).map(|_| self.graph.fresh()));
                    }
                }
                let expected = member.receiver.instance(&mut self.graph, &self.model, &variables);
                this = if expected == UNKNOWN { receiver } else { expected };
                if site.is_none() {
                    if this == UNKNOWN && matches!(member.receiver, Shape::v_Opaque) {
                        if let Some((contract, _)) = target.strip_prefix('@').and_then(|s| s.split_once('.')) {
                            this = self.graph.parameter("Self", vec![contract.into()]);
                            self.model.install_members(&mut self.graph, &self.rules, this, "Self", &[contract.into()]);
                            if member.parameters > 0 {
                                self.graph.arguments.insert((this, contract.to_owned()), variables[header.variables..].to_vec());
                            }
                        }
                    }
                    self.active.insert("Self".into(), this);
                }
                variables.push(this);
            }
            (variables, this)
        };
        if let Some(site) = site { self.graph.projection_site = site; }
        if !header.applications.is_empty() {
            self.model.apply_traits(&mut self.graph, site, &header.applications, &variables);
        }
        #[cfg(rv_scanner)]
        if let Some(site) = site.filter(|_| header.variables != 0 || !header.bounds.is_empty()) {
            use super::scanner::{rv_signature_checks, rv_SlotCheck as Check, RvList};
            let bounds = header.bounds.iter().map(|(i, name)| (*i as u64, name.clone())).collect();
            rv_signature_checks(header.variables as u64, RvList::new(variables.clone()), RvList::new(bounds),
                |item| match item {
                    Check::v_Argument(index, id) => self.graph.generic_argument(site, index as usize, id, reference),
                    Check::v_Bound(id, name) => self.graph.bound(site, id, &name, definition),
                });
        }
        #[cfg(not(rv_scanner))]
        if let Some(site) = site {
            for (index, &slot) in variables.iter().take(header.variables).enumerate() {
                self.graph.generic_argument(site, index, slot, reference);
            }
            for (index, bound) in &header.bounds {
                if let Some(&id) = variables.get(*index) {
                    self.graph.bound(site, id, bound, definition);
                }
            }
        }
        let inputs = header
            .params
            .iter()
            .map(|p| p.instance(&mut self.graph, &self.model, &variables))
            .collect();
        let output = header
            .output
            .instance(&mut self.graph, &self.model, &variables);
        Interface {
            pending: UNKNOWN,
            receiver: this,
            inputs,
            output,
            definition,
        }
    }
}
