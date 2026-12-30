// SPDX-License-Identifier: GPL-3.0-only
//! Target-independent type facts. Index zero is reserved for types owned
//! by the host, unrecognized signatures and incomplete expressions. A "?" is
//! a fresh inference variable, never shared between different calls.
use super::interpolation::Field;
use super::ir::{Argument, Call, Checked, Instruction};
#[cfg(not(rv_scanner))]
use super::ir::{Op, Rule};
#[cfg(rv_scanner)]
use super::scanner::{self, rv_TermClass as TermClass, rv_ConstraintEdit as Edit};
#[cfg(rv_scanner)]
pub(super) use super::scanner::rv_Projection as Projection;
#[cfg(rv_scanner)]
use super::scanner::rv_TypeDemand as Demand;
#[cfg(not(rv_scanner))]
use std::{borrow::Cow, sync::Arc};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(super) type LocalTypes = BTreeMap<usize, String>;

pub(super) type Id = u64;
pub(super) const UNKNOWN: Id = 0;

// A view keeps its own type even when another view yields the same
// items. The single internal argument is the element type, including
// when a generic call produces the view.
#[cfg(not(rv_scanner))]
pub(super) const VIEWS: &[(&str, &str)] = &[
    ("bytes.Chunks", "bytes"),
    ("bytes.Windows", "bytes"),
    ("bytes.Lines", "bytes"),
    ("text.Lines", "text"),
    ("text.TrimmedLines", "text"),
    ("text.Split", "text"),
    ("text.Words", "text"),
    ("text.Codepoints", "int"),
    ("text.Lowercase", "int"),
    ("text.Uppercase", "int"),
    ("unicode.Graphemes", "text"),
];

// Shape restoration borrows these names for the life of the process.
// Initialize the catalog once without entering the SDK declaration parser.
#[cfg(rv_scanner)]
pub(super) fn views() -> &'static [(String, String)] {
    static VIEWS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    VIEWS.get_or_init(|| super::scanner::rv_type_views().into_vec())
}

pub(super) fn view_index(name: &str) -> Option<usize> {
    if !name.contains('.') {
        return None;
    }
    #[cfg(rv_scanner)]
    let index = views().iter().position(|(view, _)| view == name);
    #[cfg(not(rv_scanner))]
    let index = VIEWS.iter().position(|&(view, _)| view == name);
    index
}

#[cfg(rv_scanner)]
pub(super) fn iterable(name: &str) -> bool {
    super::scanner::rv_iterable_value(name.into(), view_index(name).is_some())
}

#[cfg(not(rv_scanner))]
pub(super) fn iterable(name: &str) -> bool {
    matches!(name, "array" | "list" | "bytes" | "text" | "set" | "map" | "iter.Iter" |
        "map_key_view" | "map_value_view") || view_index(name).is_some()
}

// Keep type arguments together. Replaying inference after resolving a field
// shares the table for the duration of a solve, with no per-term reference counts.
// The parser lends a single graph to each RustV update. Leave the table
// unallocated until the first term, just like the independent bootstrap.
#[cfg(rv_scanner)]
#[derive(Default)]
pub(super) struct Terms(pub Option<scanner::rv_TermTable>);

#[cfg(rv_scanner)]
impl Terms {
    fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |t| t.p_nodes.as_slice().len())
    }

    fn add(&mut self, name: &str, args: &[Id], class: scanner::rv_TermClass) -> Id {
        let table = self.0.take().unwrap_or_else(scanner::rv_term_table);
        let (table, id) = scanner::rv_append_term(
            table, name.to_owned(), class, args.len() as u64, |i| args[i as usize],
        );
        self.0 = Some(table);
        id
    }

    pub fn at(&self, id: Id) -> Term<'_> {
        let table = self.0.as_ref().expect("allocated inference term");
        let node = table.p_nodes.as_slice()[id as usize];
        let label = table.p_labels.as_slice()[id as usize];
        let start = node.p_start as usize;
        Term {
            name: &table.p_symbols.as_slice()[label.p_symbol as usize].p_name,
            args: &table.p_arguments.as_slice()[start..start + node.p_arity as usize],
            kind: node.p_kind,
            record: label.p_record,
        }
    }
}

#[cfg(not(rv_scanner))]
#[derive(Default)]
pub(super) struct Terms {
    nodes: Vec<Node>,
    pub arguments: Arc<Vec<Id>>,
}

#[cfg(not(rv_scanner))]
struct Node {
    name: Cow<'static, str>,
    end: usize,
}

pub(super) struct Term<'a> {
    pub name: &'a str,
    #[cfg(rv_scanner)]
    pub kind: scanner::rv_TypeKind,
    #[cfg(rv_scanner)]
    record: bool,
    pub args: &'a [Id],
}

#[cfg(not(rv_scanner))]
impl Terms {
    fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn at(&self, id: Id) -> Term<'_> {
        // Slot zero is the empty unknown term. All other ranges start
        // at the preceding end, even when several leaf types are adjacent.
        let index = id as usize;
        let node = &self.nodes[index];
        let start = self.nodes[index.saturating_sub(1)].end;
        Term { name: &node.name, args: &self.arguments[start..node.end] }
    }

}

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
pub(super) enum Projection {
    Direct,
    Item(Id),
    IterIndex(Id),
    IterValue(Id, Id),
    Tuple(usize),
    Payload,
    Error,
    Input(usize),
    Output,
}

impl Projection {
    #[cfg(rv_scanner)]
    fn select(self, source: &Term) -> Id {
        scanner::rv_select_projection(source.kind, source.args.len() as u64, self,
                                      |index| source.args[index as usize])
    }

    #[cfg(not(rv_scanner))]
    fn select(self, source: &Term) -> Id {
        match (self, source.name, source.args) {
            (Self::Item(byte), "bytes", _) => byte,
            (Self::Item(_) | Self::IterValue(..), "array", &[first, _]) => first,
            (Self::Item(_), "list", &[first]) => first,
            (Self::IterIndex(_), "map", &[key, _]) => key,
            (
                Self::IterIndex(index),
                "array" | "list" | "bytes" | "text" | "set" | "iter.Iter" | "map_key_view" | "map_value_view",
                _,
            ) => index,
            (Self::IterIndex(index), view, _) if view_index(view).is_some() => index,
            (Self::IterValue(..), view, &[item]) if view_index(view).is_some() => item,
            (Self::IterValue(byte, _), "bytes", _) => byte,
            (Self::IterValue(_, ch), "text", _) => ch,
            (Self::IterValue(..), "list" | "set" | "iter.Iter", &[item]) => item,
            (Self::IterValue(..), "map_key_view", &[key, _]) => key,
            (Self::IterValue(..), "map" | "map_value_view", &[_, value]) => value,
            (Self::Tuple(index), "tuple", args) => args.get(index).copied().unwrap_or(UNKNOWN),
            (Self::Payload, "option" | "result", &[first, ..]) => first,
            (Self::Error, "result", &[_, error]) => error,
            (Self::Input(index), "fn", [inputs @ .., _]) => {
                inputs.get(index).copied().unwrap_or(UNKNOWN)
            }
            (Self::Output, "fn", [.., output]) => *output,
            _ => UNKNOWN,
        }
    }
}

#[cfg(not(rv_scanner))]
struct Edge {
    pub expected: Id,
    pub actual: Id,
    pub access: Projection,
}

pub(super) struct Solution {
    pub links: Vec<Id>,
    pub conflicts: Vec<(usize, Id, Id)>,
    pub waiting: Vec<Id>,
}

#[cfg(rv_scanner)]
pub(super) fn root(links: &[Id], id: Id) -> Id {
    super::scanner::rv_linked_type(links.len() as u64, id, |i| links[i as usize])
}

#[cfg(not(rv_scanner))]
pub(super) fn root(links: &[Id], mut id: Id) -> Id {
    for _ in 0..links.len() {
        if id >= links.len() as Id {
            return UNKNOWN;
        }
        let next = links[id as usize];
        if next == id {
            return id;
        }
        id = next;
    }
    UNKNOWN
}

#[test]
fn type_root_bounds() {
    assert_eq!(root(&[0, 1], Id::MAX), UNKNOWN);
    assert_eq!(root(&[0, 2], 1), UNKNOWN);
    assert_eq!(root(&[0, 2, 1], 2), UNKNOWN);
    assert_eq!(root(&[0, 2, 2], 1), 2);
}

#[cfg(rv_scanner)]
fn solve_types(terms: &Terms, constraints: &Option<scanner::rv_ConstraintTable>) -> Solution {
    let Some(table) = &terms.0 else {
        return Solution { links: Vec::new(), waiting: Vec::new(), conflicts: Vec::new() };
    };
    let edges = constraints.as_ref().map_or_else(
        || scanner::RvList::new(Vec::new()), |c| c.p_edges.clone(),
    );
    let result = scanner::rv_infer_types(table.p_nodes.clone(), table.p_arguments.clone(), edges);
    Solution {
        links: result.p_links.into_vec(),
        waiting: result.p_waiting.into_vec(),
        conflicts: result.p_conflicts.into_vec().into_iter().map(|c| {
            (c.p_edge as usize, c.p_expected, c.p_actual)
        }).collect(),
    }
}

#[cfg(not(rv_scanner))]
fn solve_types(terms: &Terms, edges: &[Edge]) -> Solution {
    enum BindingCheck { Valid, Opaque, Recursive }

    fn can_bind(terms: &Terms, links: &[Id], variable: Id, other: Id) -> BindingCheck {
        let mut pending = vec![other];
        let mut seen = HashSet::new();
        while let Some(next) = pending.pop() {
            let id = root(links, next);
            if id == variable { return BindingCheck::Recursive; }
            if id == UNKNOWN { return BindingCheck::Opaque; }
            let args = terms.at(id).args;
            if !args.is_empty() && seen.insert(id) { pending.extend(args.iter().copied()); }
        }
        BindingCheck::Valid
    }

    let mut links: Vec<_> = (0..terms.len() as Id).collect();
    let mut ranks = vec![0u8; terms.len()];
    let mut conflicts = vec![];
    let mut queue = Vec::new();
    let mut waiting = vec![];
    let mut seen = HashSet::new();
    for (i, edge) in edges.iter().enumerate() {
        queue.clear();
        let actual = match edge.access {
            Projection::Direct => edge.actual,
            access => {
                let source = &terms.at(root(&links, edge.actual));
                if source.name == "?" {
                    waiting.push(i as Id);
                }
                access.select(source)
            }
        };
        queue.push((edge.expected, actual));
        let mut pairs = 0;
        seen.clear();
        while let Some((a, b)) = queue.pop() {
            let (a, b) = (root(&links, a), root(&links, b));
            if a == b || a == UNKNOWN || b == UNKNOWN {
                continue;
            }
            let left = &terms.at(a);
            let right = &terms.at(b);
            if left.name == "?" && right.name == "?" {
                let (x, y) = (a as usize, b as usize);
                if ranks[x] < ranks[y] {
                    links[x] = b;
                } else {
                    links[y] = a;
                    if ranks[x] == ranks[y] { ranks[x] += 1; }
                }
            } else if left.name == "?" || right.name == "?" {
                let (variable, term) = if left.name == "?" { (a, b) } else { (b, a) };
                if terms.at(term).args.is_empty() {
                    links[variable as usize] = term;
                    continue;
                }
                match can_bind(terms, &links, variable, term) {
                    BindingCheck::Valid => links[variable as usize] = term,
                    BindingCheck::Opaque => (),
                    BindingCheck::Recursive => {
                        conflicts.push((i, a, b));
                        break;
                    }
                }
            } else if left.name != right.name || left.args.len() != right.args.len() {
                conflicts.push((i, a, b));
                break;
            } else {
                pairs += 1;
                if pairs > 32 && !seen.insert((a, b)) { continue; }
                queue.extend(
                    left.args
                        .iter()
                        .copied()
                        .zip(right.args.iter().copied())
                        .rev(),
                );
            }
        }
        if conflicts.len() == 64 {
            break;
        }
    }
    Solution { links, conflicts, waiting }
}

#[derive(Clone, Copy)]
enum Requirement {
    Field(Field),
    Equality,
    Comparison,
    Add,
    Append,
    Number,
    Signed,
    Integer,
    Range,
    Iteration { paired: bool },
    Index,
    ArrayIndex(u64),
    Slice,
    Tuple(usize),
    Payload { exit: Id, local: bool },
    Call(usize),
}

impl Requirement {
    #[cfg(not(rv_scanner))]
    fn bound(self) -> Option<&'static str> {
        match self {
            Self::Field(Field::Display) => Some("show"),
            Self::Add | Self::Append => Some("add"),
            Self::Number | Self::Field(Field::Signed) => Some("number"),
            Self::Integer | Self::Range | Self::Field(Field::Integer) => Some("integer"),
            Self::Signed => Some("signed"),
            Self::Field(Field::Float) => Some("float"),
            Self::Equality => Some("eq"),
            Self::Comparison => Some("<="),
            _ => None,
        }
    }

    #[cfg(not(rv_scanner))]
    fn structural(self, term: &Term) -> bool {
        matches!(self, Self::Equality | Self::Comparison)
            && !matches!(term.name, "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "f32" | "f64" | "bool" |
                "bytes" | "unit" | "text" | "path")
    }

    #[cfg(rv_scanner)]
    fn operation(self) -> super::scanner::rv_ValueUse {
        use super::scanner::rv_ValueUse as Use;
        match self {
            Self::Field(Field::Display) => Use::v_Display,
            Self::Field(Field::Signed) => Use::v_Sign,
            Self::Field(Field::Integer) => Use::v_Radix,
            Self::Field(Field::Float) => Use::v_Precision,
            Self::Equality | Self::Comparison => Use::v_Compare,
            Self::Add => Use::v_Add,
            Self::Append => Use::v_Append,
            Self::Number => Use::v_Number,
            Self::Signed => Use::v_Signed,
            Self::Integer => Use::v_Integer,
            Self::Range => Use::v_Range,
            Self::Iteration { paired } => Use::v_Iteration(paired),
            Self::Index => Use::v_Index,
            Self::ArrayIndex(_) => Use::v_ArrayIndex,
            Self::Slice => Use::v_Slice,
            Self::Tuple(index) => Use::v_Tuple(index as u64),
            Self::Payload { .. } => Use::v_Payload,
            Self::Call(count) => Use::v_Call(count as u64),
        }
    }

    #[cfg(not(rv_scanner))]
    fn problem(self, term: &Term) -> Option<&'static str> {
        let name = term.name;
        let integer = matches!(name, "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32");
        let number = integer || matches!(name, "f32" | "f64");
        match self {
            Self::Field(format) => format.problem(name),
            Self::Add if !number && name != "text" =>
                Some("`+` expects two text values or two numbers of the same type"),
            Self::Append if !number && name != "text" =>
                Some("`+=` expects two text values or two numbers of the same type"),
            Self::Number if !number => Some("arithmetic requires two numbers of the same type"),
            Self::Signed if !matches!(name, "i8" | "i16" | "i32" | "i64" | "f32" | "f64") =>
                Some("negation requires a signed integer or float"),
            Self::Integer if !integer => Some("bit operations require integers"),
            Self::Range if !integer => Some("a range needs integer endpoints of the same width and sign"),
            Self::Iteration { paired: false } if name == "map" => {
                Some("a map loop needs both a key and a value binding")
            }
            Self::Iteration { .. } if !iterable(name) => Some("expected a collection or iterator after `in`"),
            Self::Index if !matches!(name, "array" | "list" | "bytes") => {
                Some("an index needs a list, array or bytes")
            }
            Self::Slice if !matches!(name, "list" | "bytes" | "text") => {
                Some("a slice needs a list, bytes or text")
            }
            Self::Call(_) if name != "fn" => Some("expected a function"),
            Self::Call(n) if term.args.len().checked_sub(1) != Some(n) => Some("function value"),
            Self::Tuple(index) if name != "tuple" || index >= term.args.len() => Some("no field"),
            Self::Payload { .. } if !matches!(name, "option" | "result") => {
                Some("`?` expects an option or result")
            }
            _ => None,
        }
    }
}

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
enum Need {
    Value(Id),
    Argument { index: usize, reference: bool },
}

#[cfg(not(rv_scanner))]
struct EmptyOption {
    pos: usize,
    outer: usize,
    slot: Id,
}

pub(super) enum Read {
    Field(String),
    Argument(String, usize),
    Associated(String),
}

#[derive(Default)]
pub(super) struct Graph {
    // Binding token to inference ID. Resolve only after the last constraint,
    // when later uses may have supplied missing generic arguments.
    pub(super) locals: Option<BTreeMap<usize, Id>>,
    pub discarded: Option<Vec<(usize, Id)>>,
    #[cfg(rv_scanner)]
    inferred: Option<scanner::rv_TypeNeeds>,
    #[cfg(not(rv_scanner))]
    inferred: Option<Vec<(usize, Id, Need)>>,
    #[cfg(not(rv_scanner))]
    empty_options: HashMap<Id, EmptyOption>,
    terms: Terms,
    parameters: HashMap<Id, super::obligations::Parameter>,
    #[cfg(not(rv_scanner))]
    scalars: [Id; 10],
    #[cfg(not(rv_scanner))]
    atoms: HashMap<String, Id>,
    pub(super) expanded: HashMap<(String, Vec<Id>), Id>,
    pub(super) expansion_limit: Option<String>,
    #[cfg(not(rv_scanner))]
    records: HashSet<Id>,
    map_pairs: HashSet<Id>,
    #[cfg(not(rv_scanner))]
    initializers: HashMap<Id, (usize, usize)>,
    deferred_fields: Vec<(usize, Id, Read)>,
    pub arguments: HashMap<(Id, String), Vec<Id>>,
    pub instances: super::obligations::Instances,
    pub associated: HashMap<(Id, String), Id>,
    pub projection_site: usize,
    // Edges preserve source order, independently of reordered named arguments.
    #[cfg(rv_scanner)]
    edges: Option<scanner::rv_ConstraintTable>,
    #[cfg(not(rv_scanner))]
    edges: Vec<Edge>,
    #[cfg(not(rv_scanner))]
    positions: Vec<usize>,
    #[cfg(not(rv_scanner))]
    implicit_units: HashMap<usize, Id>,
    #[cfg(not(rv_scanner))]
    bindings: Vec<(usize, usize, Id)>,
    calls: HashMap<usize, (usize, Definition)>,
    // Expression starts already have dense, per-file token indices.
    values: Vec<(usize, Id)>,
    bit_casts: Vec<(usize, Id, Id)>,
    requirements: Vec<(usize, Id, Requirement)>,
    bounds: Vec<(usize, Id, String, Option<Definition>)>,
    notes: Vec<(usize, &'static str, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Definition {
    pub file: usize,
    pub offset: usize,
    pub kind: &'static str,
}

#[derive(Clone, Copy)]
pub(super) enum Hint {
    Propagate,
    RemoveSemicolon(usize),
}

pub(super) struct Issue {
    pub offset: usize,
    pub call: Option<(usize, Definition)>,
    pub code: &'static str,
    pub title: String,
    pub hint: Option<Hint>,
}

impl Graph {
    #[cfg(rv_scanner)]
    pub fn discarded_results(&self, links: &[Id]) -> Vec<usize> {
        let entries = self.discarded.as_deref().unwrap_or_default();
        super::scanner::rv_discarded_results(entries.len() as u64, |i| {
            let (token, id) = entries[i as usize];
            (token as u64, id)
        }, |id| self.terms.at(root(links, id)).name.to_string())
            .into_vec().into_iter().map(|i| i as usize).collect()
    }

    #[cfg(not(rv_scanner))]
    pub fn discarded_results(&self, links: &[Id]) -> Vec<usize> {
        self.discarded.iter().flatten().filter_map(|&(token, id)| {
            (id != UNKNOWN && self.terms.at(root(links, id)).name == "result").then_some(token)
        }).collect()
    }

    pub fn local(&mut self, token: usize, id: Id) {
        if let Some(locals) = &mut self.locals { locals.insert(token, id); }
    }

    pub fn binding(&mut self, token: usize, end: usize, id: Id) {
        self.local(token, id);
        #[cfg(rv_scanner)]
        self.demand(token, Demand::v_Binding(end as u64, id));
        #[cfg(not(rv_scanner))]
        if self.inferred.is_some() && id != UNKNOWN && !self.is_copy_scalar(id) {
            self.bindings.push((token, end, id));
        }
    }

    pub fn require_types(&mut self) {
        #[cfg(rv_scanner)]
        let requests = scanner::rv_type_needs();
        #[cfg(not(rv_scanner))]
        let requests = Vec::new();
        self.inferred = Some(requests);
    }

    // Only demand type information at sites that need it to create a
    // value. Flow variables for a diverging arm and incomplete host types
    // can legitimately stay open after solving the surrounding program.
    #[cfg(not(rv_scanner))]
    fn need(&mut self, pos: usize, slot: Id, cause: Need) {
        if let Some(requests) = &mut self.inferred {
            if slot != UNKNOWN && self.terms.at(slot).name == "?" {
                requests.push((pos, slot, cause));
            }
        }
    }

    #[cfg(rv_scanner)]
    fn demand(&mut self, pos: usize, action: Demand) -> Id {
        let Some(table) = &self.terms.0 else { return UNKNOWN };
        let Some(pending) = self.inferred.take() else { return UNKNOWN };
        let (needs, literal) = scanner::rv_demand_type(
            pending, table.p_nodes.clone(), table.p_arguments.clone(), pos as u64, action,
            |id| self.is_copy_scalar(id),
        );
        self.inferred = Some(needs);
        literal
    }

    #[cfg(rv_scanner)]
    fn check_holes(&mut self, links: &[Id], words: &[String]) {
        let Some(table) = &self.terms.0 else { return };
        let Some(needs) = self.inferred.take() else { return };
        if needs.p_requests.as_slice().is_empty() && needs.p_literals.as_map().is_empty() { return; }
        let notes = scanner::rv_missing_types(
            needs, table.p_nodes.clone(), table.p_arguments.clone(), |id| root(links, id),
            64usize.saturating_sub(self.notes.len()) as u64, |i| words[i as usize].clone(),
            |id| self.describe(links, id),
        );
        for (pos, message) in notes.into_vec() {
            self.note(pos as usize, "E0282", message);
        }
    }

    // A type argument can itself contain placeholders, as in list<_>.
    // Visit shared subtrees once even if an alias repeats its argument.
    #[cfg(not(rv_scanner))]
    fn need_shape(&mut self, pos: usize, value: Id, cause: Need) {
        if self.inferred.is_none() || value == UNKNOWN { return; }
        if self.terms.at(value).args.is_empty() {
            return self.need(pos, value, cause);
        }
        let mut seen = HashSet::new();
        let mut stack = vec![value];
        while let Some(id) = stack.pop() {
            if !seen.insert(id) { continue; }
            let term = &self.terms.at(id);
            if term.name == "?" {
                self.need(pos, id, cause);
            } else {
                stack.extend(term.args.iter().copied());
            }
        }
    }

    pub fn generic_argument(&mut self, pos: usize, index: usize, slot: Id, reference: bool) {
        #[cfg(rv_scanner)]
        self.demand(pos, Demand::v_Argument(slot, index as u64, reference));
        #[cfg(not(rv_scanner))]
        self.need_shape(pos, slot, Need::Argument { index, reference });
    }

    pub fn incomplete_value(&mut self, pos: usize, value: Id) {
        #[cfg(rv_scanner)]
        self.demand(pos, Demand::v_Value(value));
        #[cfg(not(rv_scanner))]
        self.need_shape(pos, value, Need::Value(value));
    }

    #[cfg(not(rv_scanner))]
    pub fn empty_option(&mut self, pos: usize) -> Id {
        let slot = self.fresh();
        let value = self.term("option", [slot]);
        if self.inferred.is_some() {
            self.empty_options.insert(value, EmptyOption { pos, outer: pos, slot });
        }
        value
    }

    // Parentheses leave a literal intact. Reading a local initialized
    // from the same literal uses its type ID at a different token.
    pub fn group(&mut self, pos: usize, value: Id) {
        #[cfg(rv_scanner)]
        self.demand(pos, Demand::v_Group(value));
        #[cfg(not(rv_scanner))]
        if let Some(literal) = self.empty_options.get_mut(&value) {
            if literal.outer == pos + 1 { literal.outer = pos; }
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn result(&mut self, pos: usize, item: Id, success: bool) -> Id {
        let slot = self.fresh();
        let args = if success { vec![item, slot] } else { vec![slot, item] };
        let value = self.term("result", args);
        self.need(pos, slot, Need::Value(value));
        value
    }

    // A type annotation can only help if the initializer's result still
    // contains the unresolved slot. Walk the solved graph, including aliases.
    #[cfg(not(rv_scanner))]
    fn binding_for(&self, links: &[Id], pos: usize, slot: Id) -> Option<usize> {
        for &(name, end, output) in &self.bindings {
            if !(name < pos && pos < end) { continue; }
            let mut pending = vec![output];
            let mut seen = HashSet::new();
            while let Some(next) = pending.pop() {
                let id = root(links, next);
                if id == slot { return Some(name); }
                if id != UNKNOWN && seen.insert(id) {
                    pending.extend(self.terms.at(id).args.iter().copied());
                }
            }
        }
        None
    }

    #[cfg(not(rv_scanner))]
    fn check_holes(&mut self, links: &[Id], words: &[String]) {
        let Some(mut requests) = self.inferred.take() else { return };
        for (value, literal) in std::mem::take(&mut self.empty_options) {
            requests.push((literal.pos, literal.slot, Need::Value(value)));
        }
        // A literal explains more than the anonymous slot of its enclosing
        // call. Emit a single diagnostic even after a chain of aliases.
        requests.sort_by_key(|(pos, _, cause)| (matches!(cause, Need::Argument { .. }), *pos));
        let mut reported = HashSet::new();
        let mut sites = HashSet::new();
        for (pos, slot, cause) in requests {
            let actual = root(links, slot);
            if self.terms.at(actual).name != "?" || !reported.insert(actual) { continue; }
            if self.notes.len() >= 64 { break; }
            // Report one cause per literal even when several of its slots are open.
            if matches!(cause, Need::Value(_)) && !sites.insert(pos) { continue; }
            let binding = self.binding_for(links, pos, actual).map(|i| &words[i]);
            let message = match cause {
                Need::Argument { index, reference: true } => {
                    let hint = binding.map_or_else(
                        || "supply a concrete function type".to_owned(),
                        |name| format!("give `{name}` a concrete type"),
                    );
                    format!("cannot infer type argument {} for this function value\n  = {hint}", index + 1)
                }
                Need::Argument { index, reference: false } => {
                    let mut message = format!(
                        "cannot infer type argument {} at this call\n  = supply explicit type arguments with ::<...>", index + 1
                    );
                    if let Some(name) = binding {
                        message.push_str(&format!(" or give `{name}` a concrete type"));
                    }
                    message
                }
                Need::Value(id) => {
                    let shape = self.describe(links, id);
                    let hint = match binding {
                        Some(name) => format!("give `{name}` a concrete type or supply explicit type arguments"),
                        None => "add a type annotation or explicit type arguments".into(),
                    };
                    format!("cannot infer a complete type for `{shape}`\n  = {hint}")
                }
            };
            self.note(pos, "E0282", message);
            if self.notes.len() >= 64 { break; }
        }
    }

    pub fn term(&mut self, name: &'static str, args: impl AsRef<[Id]>) -> Id {
        #[cfg(rv_scanner)]
        return self.terms.add(name, args.as_ref(), TermClass::v_Fresh);
        #[cfg(not(rv_scanner))]
        self.add_term(Cow::Borrowed(name), args.as_ref())
    }

    #[cfg(not(rv_scanner))]
    fn add_term(&mut self, name: Cow<'static, str>, args: &[Id]) -> Id {
        if self.terms.nodes.is_empty() {
            self.terms.nodes.push(Node { name: "_".into(), end: 0 });
        }
        let id = self.terms.len() as Id;
        if !args.is_empty() {
            Arc::make_mut(&mut self.terms.arguments).extend_from_slice(args);
        }
        self.terms.nodes.push(Node { name, end: self.terms.arguments.len() });
        id
    }

    pub fn bit_cast(&mut self, pos: usize, source: Id, target: Id) {
        self.bit_casts.push((pos, source, target));
    }

    #[cfg(rv_scanner)]
    pub fn atom(&mut self, name: &str) -> Id {
        self.terms.add(name, &[], TermClass::v_Atom)
    }

    #[cfg(not(rv_scanner))]
    pub fn atom(&mut self, name: &str) -> Id {
        let slot = match name {
            "bool" => 0,
            "int" => 1,
            "text" => 2,
            "unit" => 3,
            "bytes" => 4,
            "i64" => 5,
            "f32" => 6,
            "f64" => 7,
            "path" => 8,
            "json.Value" => 9,
            _ => {
                if let Some(&id) = self.atoms.get(name) {
                    return id;
                }
                let id = self.add_term(Cow::Owned(name.into()), &[]);
                self.atoms.insert(name.to_owned(), id);
                return id;
            }
        };
        if self.scalars[slot] == UNKNOWN {
            self.scalars[slot] = self.add_term(Cow::Owned(name.into()), &[]);
        }
        self.scalars[slot]
    }

    #[cfg(rv_scanner)]
    pub fn is_copy_scalar(&self, id: Id) -> bool {
        let Some(table) = &self.terms.0 else { return false };
        table.p_labels.as_slice().get(id as usize).is_some_and(|label| {
            table.p_symbols.as_slice()[label.p_symbol as usize].p_scalar
        })
    }

    #[cfg(not(rv_scanner))]
    pub fn is_copy_scalar(&self, id: Id) -> bool {
        self.terms.nodes.get(id as usize).is_some_and(|term| {
            matches!(term.name.as_ref(), "int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "f32" | "f64" | "bool" | "unit")
        })
    }

    pub fn parameter(&mut self, name: &str, bounds: Vec<String>) -> Id {
        // A separate nominal identity prevents one declaration's T from
        // acquiring constraints from an unrelated declaration or record.
        #[cfg(rv_scanner)]
        let id = self.terms.add(&format!("$param{}", self.parameters.len()), &[], TermClass::v_Fresh);
        #[cfg(not(rv_scanner))]
        let id = self.add_term(Cow::Owned(format!("$param{}", self.parameters.len())), &[]);
        self.parameters.insert(id, super::obligations::Parameter { name: name.into(), bounds });
        id
    }

    pub fn parameter_bounds(&self, id: Id) -> &[String] {
        self.parameters.get(&id).map_or(&[], |p| p.bounds.as_slice())
    }

    pub fn parameter_name(&self, id: Id) -> Option<&str> {
        self.parameters.get(&id).map(|p| p.name.as_str())
    }

    pub fn fresh(&mut self) -> Id {
        self.term("?", [])
    }

    #[cfg(rv_scanner)]
    pub fn callable_parts(&self, id: Id) -> (super::scanner::rv_TypeKind, super::scanner::RvList<Id>) {
        use scanner::{rv_TypeKind, RvList};
        if id == UNKNOWN { return (rv_TypeKind::v_Named(0), RvList::new(Vec::new())); }
        let ty = self.terms.at(id);
        (ty.kind, RvList::new(ty.args.to_vec()))
    }

    pub fn parts(&self, id: Id) -> Option<(&str, &[Id])> {
        if id == UNKNOWN {
            return None;
        }
        let term = &self.terms.at(id);
        Some((term.name, term.args))
    }

    pub fn note(&mut self, pos: usize, code: &'static str, message: String) {
        if self.notes.len() < 64 {
            self.notes.push((pos, code, message));
        }
    }

    #[cfg(rv_scanner)]
    pub fn record(&mut self, name: &str, args: &[Id]) -> Id {
        self.terms.add(name, args, TermClass::v_Record)
    }

    #[cfg(not(rv_scanner))]
    pub fn record(&mut self, name: &str, args: &[Id]) -> Id {
        if args.is_empty() {
            return self.atom(name);
        }
        let id = self.add_term(Cow::Owned(name.into()), args);
        self.records.insert(id);
        id
    }

    // Reserve a constraint before the fields. This lets an annotation
    // reach the innermost argument of Cell(Cell(value)) before binding
    // either type parameter. A later read must keep its original type.
    pub fn constructor(&mut self, pos: usize, output: Id) {
        #[cfg(rv_scanner)]
        let record = output != UNKNOWN && self.terms.at(output).record;
        #[cfg(not(rv_scanner))]
        let record = self.records.contains(&output);
        if record {
            self.reserve(pos, output);
        }
    }

    // A surrounding annotation or return type constrains the branches
    // before the first arm does. Pin a mismatch to the offending value.
    pub fn branch(&mut self, pos: usize) -> Id {
        let output = self.fresh();
        self.reserve(pos, output);
        output
    }

    // Apply the contextual type of a closure before checking its body.
    // Otherwise, a wrong return value could decide a parameter's type.
    pub fn closure(&mut self, pos: usize, parts: Vec<Id>) -> Id {
        #[cfg(not(rv_scanner))]
        let arity = parts.len().saturating_sub(1);
        let id = self.term("fn", parts);
        #[cfg(rv_scanner)]
        self.demand(pos, Demand::v_Inputs(id));
        #[cfg(not(rv_scanner))]
        for index in 0..arity {
            self.need(pos, self.terms.at(id).args[index], Need::Value(id));
        }
        self.reserve(pos, id);
        id
    }

    #[cfg(rv_scanner)]
    fn apply(&mut self, pos: usize, edit: Edit) -> Option<usize> {
        let table = self.edges.take().unwrap_or_else(scanner::rv_constraint_table);
        let (table, edge) = scanner::rv_edit_constraints(table, pos as u64, edit);
        self.edges = Some(table);
        edge.map(|i| i as usize)
    }

    #[cfg(rv_scanner)]
    fn constraints(&self) -> &scanner::rv_ConstraintTable {
        self.edges.as_ref().expect("allocated inference constraints")
    }

    #[cfg(rv_scanner)]
    fn reserve(&mut self, pos: usize, output: Id) {
        self.apply(pos, Edit::v_Reserve(output));
    }

    #[cfg(not(rv_scanner))]
    fn reserve(&mut self, pos: usize, output: Id) {
        self.initializers.insert(output, (pos, self.edges.len()));
        self.edges.push(Edge {
            expected: UNKNOWN,
            actual: output,
            access: Projection::Direct,
        });
        self.positions.push(pos);
    }

    #[cfg(rv_scanner)]
    fn constrain(&mut self, pos: usize, expected: Id, actual: Id) -> Option<usize> {
        self.apply(pos, Edit::v_Expect(expected, actual))
    }

    #[cfg(not(rv_scanner))]
    fn constrain(&mut self, pos: usize, expected: Id, actual: Id) -> Option<usize> {
        if expected == actual || expected == UNKNOWN || actual == UNKNOWN {
            return None;
        }
        if let Some((start, edge)) = self.initializers.get(&actual) {
            if pos == *start && self.edges[*edge].expected == UNKNOWN {
                self.edges[*edge].expected = expected;
                return Some(*edge);
            }
        }
        let index = self.edges.len();
        self.edges.push(Edge {
            expected,
            actual,
            access: Projection::Direct,
        });
        self.positions.push(pos);
        Some(index)
    }

    pub fn expect(&mut self, pos: usize, expected: Id, actual: Id) {
        self.constrain(pos, expected, actual);
    }

    pub fn implicit_unit(&mut self, pos: usize, expected: Id, discarded: Id) {
        let unit = self.atom("unit");
        #[cfg(rv_scanner)]
        self.apply(pos, Edit::v_Unit(expected, unit, discarded));
        #[cfg(not(rv_scanner))]
        if let Some(edge) = self.constrain(pos, expected, unit) {
            self.implicit_units.insert(edge, discarded);
        }
    }

    #[cfg(rv_scanner)]
    pub fn argument(&mut self, call: &mut Call, input: Argument, definition: Option<Definition>) {
        let actual = input.actual;
        let (count, unary, link) = super::scanner::rv_constrain_argument(
            call.count as u64, input.parameter as u64, actual.token as u64,
            input.expected, actual.ty, definition.is_some(),
            |at, expected, ty| self.constrain(at as usize, expected, ty).map(|edge| edge as u64),
        );
        call.count = count as usize;
        call.unary = unary.then_some(actual);
        if let (Some(edge), Some(declaration)) = (link, definition) {
            self.calls.insert(edge as usize, (call.site, declaration));
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn argument(&mut self, call: &mut Call, input: Argument, definition: Option<Definition>) {
        let actual = input.actual;
        call.count += 1;
        call.unary = (call.count == 1 && input.parameter == 0).then_some(actual);
        if input.expected == UNKNOWN { return; }
        if let (Some(edge), Some(declaration)) = (
            self.constrain(actual.token, input.expected, actual.ty), definition,
        ) {
            self.calls.insert(edge, (call.site, declaration));
        }
    }

    pub fn has_bounds(&self) -> bool {
        !self.bounds.is_empty()
    }

    pub fn bound(&mut self, site: usize, id: Id, bound: &str, definition: Option<Definition>) {
        self.bounds.push((site, id, bound.into(), definition));
    }

    pub fn field(&mut self, pos: usize, id: Id, format: Field) {
        self.require(pos, id, Requirement::Field(format));
    }

    pub fn call(&mut self, pos: usize, ty: Id, arity: usize) {
        self.require(pos, ty, Requirement::Call(arity));
    }

    pub fn project(&mut self, pos: usize, id: Id, access: Projection) -> Id {
        if id == UNKNOWN {
            return UNKNOWN;
        }
        let source = &self.terms.at(id);
        if source.name != "?" {
            return access.select(source);
        }
        // The receiver can be the inferred item of an earlier subscript.
        // Preserve source order so the next constraint sees its actual type.
        let target = self.fresh();
        #[cfg(rv_scanner)]
        self.apply(pos, Edit::v_Project(target, id, access));
        #[cfg(not(rv_scanner))]
        {
            self.edges.push(Edge {
                expected: target,
                actual: id,
                access,
            });
            self.positions.push(pos);
        }
        target
    }

    // Keep the map-specific hint only for a malformed pair. An error
    // inside the key or value still reports its own component type.
    pub fn map_pair(&mut self, key: Id, value: Id) -> Id {
        let id = self.term("tuple", [key, value]);
        self.map_pairs.insert(id);
        id
    }

    #[cfg(rv_scanner)]
    pub fn range(&mut self, first: (usize, Id), last: (usize, Id)) {
        super::scanner::rv_constrain_range(
            first.0 as u64, first.1, last.0 as u64, last.1, |action| self.operand_action(action),
        );
    }

    #[cfg(not(rv_scanner))]
    pub fn range(&mut self, first: (usize, Id), last: (usize, Id)) {
        let (pos, value) = if first.1 == UNKNOWN { last } else { first };
        self.require(pos, value, Requirement::Range);
        self.expect(last.0, first.1, last.1);
    }

    #[cfg(rv_scanner)]
    pub fn iteration(&mut self, pos: usize, source: Id, paired: bool) -> (Id, Id) {
        super::scanner::rv_constrain_iteration(
            pos as u64, source, paired, |action| self.operand_action(action),
        )
    }

    #[cfg(not(rv_scanner))]
    // A map yields keys and values. Other paired forms yield a numeric
    // index and the same element as a single binding. Defer either lookup
    // for a generic source, just like indexing the result of a call.
    pub fn iteration(&mut self, pos: usize, source: Id, paired: bool) -> (Id, Id) {
        if source == UNKNOWN {
            return (UNKNOWN, UNKNOWN);
        }
        self.require(pos, source, Requirement::Iteration { paired });
        let integer = self.atom("int");
        let text = self.atom("text");
        let item = self.project(pos, source, Projection::IterValue(integer, text));
        if paired {
            (
                self.project(pos, source, Projection::IterIndex(integer)),
                item,
            )
        } else {
            (item, UNKNOWN)
        }
    }

    #[cfg(rv_scanner)]
    fn read_type(&mut self, pos: usize, id: Id, access: super::scanner::rv_OperandRead) -> Id {
        super::scanner::rv_constrain_read(pos as u64, id, access, |action| self.operand_action(action))
    }

    #[cfg(rv_scanner)]
    pub fn constant_index(&mut self, pos: usize, id: Id, index: u64) {
        self.read_type(pos, id, super::scanner::rv_OperandRead::v_At(index));
    }

    #[cfg(not(rv_scanner))]
    pub fn constant_index(&mut self, pos: usize, id: Id, index: u64) {
        if id != UNKNOWN {
            self.requirements.push((pos, id, Requirement::ArrayIndex(index)));
        }
    }

    #[cfg(rv_scanner)]
    pub fn subscript(&mut self, pos: usize, id: Id, slice: bool) -> Id {
        use super::scanner::rv_OperandRead::{v_Slice, v_Index};
        self.read_type(pos, id, if slice { v_Slice } else { v_Index })
    }

    #[cfg(not(rv_scanner))]
    pub fn subscript(&mut self, pos: usize, id: Id, slice: bool) -> Id {
        if id == UNKNOWN {
            return UNKNOWN;
        }
        if slice {
            self.require(pos, id, Requirement::Slice);
            return id;
        }
        self.require(pos, id, Requirement::Index);
        let byte = self.atom("int");
        self.project(pos, id, Projection::Item(byte))
    }

    // The record behind a generic result may be unknown until a call
    // argument or a previous field resolves. Reserve this read's place
    // before any later annotation can constrain its result.
    pub fn defer_field(&mut self, pos: usize, receiver: Id, field: &str) -> Id {
        self.defer_read(pos, receiver, Read::Field(field.into()))
    }

    pub fn trait_argument(&mut self, pos: usize, receiver: Id, name: &str, slot: usize) -> Id {
        if receiver == UNKNOWN { return UNKNOWN; }
        if let Some(args) = self.arguments.get(&(receiver, name.to_owned())) {
            return args.get(slot).copied().unwrap_or(UNKNOWN);
        }
        self.defer_read(pos, receiver, Read::Argument(name.into(), slot))
    }

    pub fn defer_read(&mut self, pos: usize, receiver: Id, read: Read) -> Id {
        let result = self.fresh();
        #[cfg(rv_scanner)]
        {
            let edge = self.apply(pos, Edit::v_Defer(result)).expect("deferred read");
            self.deferred_fields.push((edge, receiver, read));
        }
        #[cfg(not(rv_scanner))]
        {
            self.deferred_fields.push((self.edges.len(), receiver, read));
            self.edges.push(Edge {
                expected: result,
                actual: UNKNOWN,
                access: Projection::Direct,
            });
            self.positions.push(pos);
        }
        result
    }

    #[cfg(rv_scanner)]
    pub fn tuple_field(&mut self, pos: usize, id: Id, field: &str) -> Id {
        let Ok(index) = field.parse::<usize>() else { return UNKNOWN; };
        self.read_type(pos, id, super::scanner::rv_OperandRead::v_Field(index as u64))
    }

    #[cfg(not(rv_scanner))]
    pub fn tuple_field(&mut self, pos: usize, id: Id, field: &str) -> Id {
        if id == UNKNOWN {
            return UNKNOWN;
        }
        let Ok(index) = field.parse() else {
            return UNKNOWN;
        };
        self.require(pos, id, Requirement::Tuple(index));
        self.project(pos, id, Projection::Tuple(index))
    }

    #[cfg(rv_scanner)]
    pub fn try_block(&mut self, pos: usize, kind: &str) -> (Id, Id) {
        super::scanner::rv_constrain_try_block(
            pos as u64, kind == "result", |action| self.operand_action(action),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn try_block(&mut self, pos: usize, kind: &str) -> (Id, Id) {
        let payload = self.fresh();
        let mut parts = vec![payload];
        if kind == "result" {
            parts.push(self.fresh());
        }
        let output = self.term(if kind == "result" { "result" } else { "option" }, parts);
        if kind == "result" {
            self.need(pos, self.terms.at(output).args[1], Need::Value(output));
        }
        self.reserve(pos, output);
        (payload, output)
    }

    #[cfg(rv_scanner)]
    pub fn payload(&mut self, pos: usize, id: Id, exit: Id, local: bool) -> Id {
        super::scanner::rv_constrain_payload(
            pos as u64, id, exit, local, |action| self.operand_action(action),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn payload(&mut self, pos: usize, id: Id, exit: Id, local: bool) -> Id {
        // The operand can already be a valid option or result while the
        // destination is still a variable. Check both after inference.
        if id == UNKNOWN {
            return UNKNOWN;
        }
        self.requirements.push((pos, id, Requirement::Payload { exit, local }));
        // RvPropagate preserves the error type, while the successful value
        // can have a different type from the enclosing function's result.
        if exit != UNKNOWN {
            let expected = self.project(pos, exit, Projection::Error);
            if expected != UNKNOWN {
                let actual = self.project(pos, id, Projection::Error);
                self.expect(pos, expected, actual);
            }
        }
        self.project(pos, id, Projection::Payload)
    }

    #[cfg(rv_scanner)]
    pub(super) fn operand_action(&mut self, action: super::scanner::rv_OperandAction) -> Id {
        use super::scanner::{rv_OperandAction::*, rv_OperandBound as Bound};
        match action {
            v_Fresh => self.fresh(),
            v_Optional(item) => self.term("option", [item]),
            v_ResultOf(ok, error) => self.term("result", [ok, error]),
            v_Future(output) => self.term("sdk.Future", [output]),
            v_Reserve(pos, value) => {
                self.reserve(pos as usize, value);
                value
            }
            v_Propagate(pos, id, exit, local) => {
                self.requirements.push((pos as usize, id, Requirement::Payload { exit, local }));
                id
            }
            v_Failure(pos, id) => self.project(pos as usize, id, Projection::v_Error),
            v_Payload(pos, id) => self.project(pos as usize, id, Projection::v_Payload),
            v_StringType => self.atom("text"),
            v_IterValue(pos, id, integer, text) => {
                self.project(pos as usize, id, Projection::v_IterValue(integer, text))
            }
            v_IterIndex(pos, id, integer) => self.project(pos as usize, id, Projection::v_IterIndex(integer)),
            v_Element(pos, id, integer) => self.project(pos as usize, id, Projection::v_Item(integer)),
            v_TupleField(pos, id, index) => self.project(pos as usize, id, Projection::v_Tuple(index)),
            v_ArrayIndex(pos, id, index) => {
                self.requirements.push((pos as usize, id, Requirement::ArrayIndex(index)));
                id
            }
            v_MarkEmpty(at, slot, value) => {
                self.demand(at as usize, Demand::v_Empty(slot, value));
                value
            }
            v_Infer(pos, slot, value) => {
                self.demand(pos as usize, Demand::v_Slot(slot, value));
                value
            }
            v_TakeEmpty(token, id) => self.demand(token as usize, Demand::v_Take(id)),
            v_Boolean => self.atom("bool"),
            v_Count => self.atom("int"),
            v_Expect(pos, expected, actual) => {
                self.expect(pos as usize, expected, actual);
                expected
            }
            v_Require(pos, id, bound) => {
                let requirement = match bound {
                    Bound::v_Equality => Requirement::Equality,
                    Bound::v_Comparison => Requirement::Comparison,
                    Bound::v_Add => Requirement::Add,
                    Bound::v_Append => Requirement::Append,
                    Bound::v_Number => Requirement::Number,
                    Bound::v_Integer => Requirement::Integer,
                    Bound::v_Signed => Requirement::Signed,
                    Bound::v_Range => Requirement::Range,
                    Bound::v_Iterable(paired) => Requirement::Iteration { paired },
                    Bound::v_Slice => Requirement::Slice,
                    Bound::v_Index => Requirement::Index,
                    Bound::v_Tuple(index) => Requirement::Tuple(index as usize),
                };
                self.require(pos as usize, id, requirement);
                id
            }
        }
    }

    #[cfg(rv_scanner)]
    pub fn wrapped_type(&mut self, name: &str, first: usize, start: usize, item: Id) -> Id {
        super::scanner::rv_constrain_constructor(
            name.into(), first as u64, start as u64, item, |action| self.operand_action(action),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn wrapped_type(&mut self, name: &str, first: usize, start: usize, item: Id) -> Id {
        match name {
            "none" => self.empty_option(first),
            "some" => self.term("option", [item]),
            "ok" => self.result(first, item, true),
            "err" => self.result(first, item, false),
            "await_rust" if item != UNKNOWN => {
                let output = self.fresh();
                let future = self.term("sdk.Future", [output]);
                self.expect(start, future, item);
                output
            }
            _ => UNKNOWN,
        }
    }

    #[cfg(rv_scanner)]
    pub fn prefix(&mut self, pos: usize, op: &str, id: Id) -> Id {
        super::scanner::rv_constrain_prefix(op.into(), pos as u64, id, |action| self.operand_action(action))
    }

    #[cfg(not(rv_scanner))]
    pub fn prefix(&mut self, pos: usize, op: &str, id: Id) -> Id {
        match op {
            "!" => {
                let boolean = self.atom("bool");
                self.expect(pos + 1, boolean, id);
                boolean
            }
            "~" => {
                self.require(pos, id, Requirement::Integer);
                id
            }
            "-" => {
                self.require(pos, id, Requirement::Signed);
                id
            }
            _ => UNKNOWN,
        }
    }

    // A checked instruction can be consumed immediately. Delayed type
    // variables keep their original slots until all constraints are solved.
    #[cfg(rv_scanner)]
    pub fn check_operation(&mut self, instruction: Instruction) -> Checked {
        let left = instruction.left;
        let right = instruction.right;
        let scalar = instruction.update && self.is_copy_scalar(right.ty);
        let (result, _) = super::scanner::rv_constrain_operation(
            instruction.op, instruction.update, scalar, instruction.site as u64,
            (left.token as u64, left.ty), (right.token as u64, right.ty),
            |action| self.operand_action(action),
        );
        Checked { result }
    }

    #[cfg(not(rv_scanner))]
    pub fn check_operation(&mut self, instruction: Instruction) -> Checked {
        use Rule::*;
        let left = instruction.left;
        let right = instruction.right;
        let (lhs, rhs) = (left.ty, right.ty);
        let mut tag = false;
        if matches!(instruction.op, Op::v_Equal | Op::v_Unequal) {
            for part in [left, right] {
                if self.empty_options.get(&part.ty).is_some_and(|lit| lit.outer == part.token) {
                    self.empty_options.remove(&part.ty);
                    tag = true;
                }
            }
        }
        let scalar = instruction.update && self.is_copy_scalar(rhs);
        let (rule, snapshot) = instruction.plan(tag, scalar);
        let mut result = lhs;
        match rule {
            v_Logical => {
                result = self.atom("bool");
                self.expect(left.token, result, lhs);
                self.expect(right.token, result, rhs);
            }
            v_Shift => {
                let count = self.atom("int");
                self.expect(right.token, count, rhs);
                self.require(instruction.site, lhs, Requirement::Integer);
            }
            _ => {
                self.expect(right.token, lhs, rhs);
                if tag || matches!(rule, v_Equality | v_Ordering) {
                    result = self.atom("bool");
                }
                let requirement = match rule {
                    v_Equality => Some(Requirement::Equality),
                    v_Ordering => Some(Requirement::Comparison),
                    v_Sum => Some(Requirement::Add),
                    v_Append => Some(Requirement::Append),
                    v_Mask => Some(Requirement::Integer),
                    v_Arithmetic => Some(Requirement::Number),
                    _ => None,
                };
                if let Some(bound) = requirement {
                    self.require(instruction.site, lhs, bound);
                }
            }
        }
        Checked { instruction, result, snapshot }
    }

    fn require(&mut self, pos: usize, id: Id, requirement: Requirement) {
        // An inferred return type may still be waiting on a call argument.
        // Keep unknown host types opaque and skip known compatible values.
        if id != UNKNOWN {
            let term = &self.terms.at(id);
            #[cfg(rv_scanner)]
            if super::scanner::rv_pending_operand(
                requirement.operation(), term.name.to_owned(), term.args.len() as u64,
                view_index(term.name).is_some(), self.parameters.contains_key(&id), self.inferred.is_some(),
            ) {
                self.requirements.push((pos, id, requirement));
            }
            #[cfg(not(rv_scanner))]
            if term.name == "?" || self.parameters.contains_key(&id) || requirement.problem(term).is_some()
                || self.inferred.is_some() && requirement.structural(term)
            {
                self.requirements.push((pos, id, requirement));
            }
        }
    }

    pub fn remember(&mut self, start: usize, end: usize, id: Id) {
        if id != UNKNOWN {
            if start >= self.values.len() {
                self.values.resize(start + 1, (0, UNKNOWN));
            }
            self.values[start] = (end, id);
        }
    }

    #[cfg(rv_scanner)]
    pub fn expression(
        &mut self,
        words: &[String],
        locals: &super::locals::Locals,
        start: usize,
        end: usize,
    ) -> Id {
        use super::scanner::{rv_expression_type, rv_integer_suffix, rv_ExpressionType};
        match rv_expression_type(
            words.len() as u64, start as u64, end as u64,
            |i| self.values.get(i as usize).map(|&(limit, id)| (limit as u64, id)),
            |i| words[i as usize].clone(),
            |i| super::literals::is_float(&words[i as usize]),
            rv_integer_suffix,
            |word| locals.ty(&word).copied().unwrap_or(UNKNOWN),
        ) {
            rv_ExpressionType::v_Term(id) => id,
            rv_ExpressionType::v_Atom(name) => self.atom(&name),
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn expression(
        &mut self,
        words: &[String],
        locals: &super::locals::Locals,
        start: usize,
        end: usize,
    ) -> Id {
        let Some(tokens) = words.get(start..end) else {
            return UNKNOWN;
        };
        if let Some(&(limit, id)) = self.values.get(start) {
            if limit == end {
                return id;
            }
        }
        match tokens {
            [word] if matches!(word.as_str(), "true" | "false") => self.atom("bool"),
            [word] if word.starts_with('"') => self.atom("text"),
            [word] if word.as_bytes().first().is_some_and(u8::is_ascii_digit) => {
                self.atom(if super::literals::is_float(word) {
                    if word.ends_with("f64") {
                        "f64"
                    } else {
                        "f32"
                    }
                } else {
                    super::integers::Integer::literal(word).name
                })
            }
            [word] => locals.ty(word).copied().unwrap_or(UNKNOWN),
            [left, right] if left == "(" && right == ")" => self.atom("unit"),
            [minus, _] if minus == "-" => self.expression(words, locals, start + 1, end),
            _ => UNKNOWN,
        }
    }

    // Read solved argument slots without copying the graph. A missing
    // substitution table denotes an already substituted declaration.
    #[cfg(rv_scanner)]
    fn render(&self, links: Option<&[Id]>, id: Id) -> Option<String> {
        super::scanner::rv_display_type(
            id, 192,
            |id| links.map_or(id, |links| root(links, id)),
            |id| {
                if let Some(parameter) = self.parameters.get(&id) {
                    return (parameter.name.clone(), 0);
                }
                let term = self.terms.at(id);
                let count = if view_index(term.name).is_some() { 0 } else { term.args.len() };
                (term.name.into(), count as u64)
            },
            |id, index| self.terms.at(id).args[index as usize],
        )
    }

    #[cfg(rv_scanner)]
    fn outline(&self, links: Option<&[Id]>, id: Id) -> String {
        let term = self.terms.at(links.map_or(id, |links| root(links, id)));
        super::scanner::rv_type_outline(term.name.into(), term.args.len() as u64)
    }

    #[cfg(rv_scanner)]
    fn describe(&self, links: &[Id], id: Id) -> String {
        self.render(Some(links), id).unwrap_or_else(|| self.outline(Some(links), id))
    }

    #[cfg(rv_scanner)]
    fn compare_types(&self, a: Id, b: Id, links: Option<&[Id]>) -> Option<(Id, Id)> {
        super::scanner::rv_type_difference(
            a, b, links.is_some(),
            |id| links.map_or(id, |links| root(links, id)),
            |a, b| {
                let (left, right) = (self.terms.at(a), self.terms.at(b));
                (left.name == right.name, left.name == "?",
                 left.args.len() as u64, right.args.len() as u64)
            },
            |id, index| self.terms.at(id).args[index as usize],
        )
    }

    #[cfg(rv_scanner)]
    fn same_type(&self, links: &[Id], a: Id, b: Id) -> bool {
        self.compare_types(a, b, Some(links)).is_none()
    }

    #[cfg(rv_scanner)]
    pub fn mismatch(&self, expected: Id, actual: Id) -> Option<(String, String)> {
        let fields = self.compare_types(expected, actual, None)?;
        Some(super::scanner::rv_conflict_labels(
            (expected, actual), fields,
            |id| self.render(None, id),
            |id| self.outline(None, id),
        ))
    }

    #[cfg(not(rv_scanner))]
    fn show(&self, links: &[Id], id: Id, budget: &mut usize) -> Option<String> {
        let id = root(links, id);
        *budget = budget.checked_sub(1)?;
        let term = &self.terms.at(id);
        if term.name == "?" || id == UNKNOWN {
            return Some("_".into());
        }
        if let Some(parameter) = self.parameters.get(&id) { return Some(parameter.name.clone()); }
        if term.args.is_empty() || view_index(term.name).is_some() {
            return Some(term.name.to_string());
        }
        let args = term
            .args
            .iter()
            .map(|&arg| self.show(links, arg, budget))
            .collect::<Option<Vec<_>>>()?;
        if term.name == "result" && args.len() == 2 && args[1] == "text" {
            return Some(format!("result<{}>", args[0]));
        }
        if term.name == "fn" {
            let (output, inputs) = args.split_last()?;
            return Some(format!("fn({}) -> {output}", inputs.join(", ")));
        }
        if term.name == "tuple" {
            let suffix = if args.len() == 1 { "," } else { "" };
            return Some(format!("({}{suffix})", args.join(", ")));
        }
        Some(format!("{}<{}>", term.name, args.join(", ")))
    }

    // Limit expansion in messages, never the validity of the underlying
    // constraint. A short alias can expand to billions of tuple fields.
    #[cfg(not(rv_scanner))]
    fn describe(&self, links: &[Id], id: Id) -> String {
        self.show(links, id, &mut 192).unwrap_or_else(|| {
            let term = &self.terms.at(root(links, id));
            match term.name {
                "tuple" => format!("tuple with {} elements", term.args.len()),
                "fn" => "fn(…) -> …".into(),
                name => format!("{name}<…>"),
            }
        })
    }

    // A suggested edit must produce the requested type, including every
    // nested argument. Opaque leaves and unsolved variables are inconclusive.
    #[cfg(not(rv_scanner))]
    fn same_type(&self, links: &[Id], a: Id, b: Id) -> bool {
        let mut pending = vec![(a, b)];
        let mut seen = HashSet::new();
        while let Some((a, b)) = pending.pop() {
            let pair = (root(links, a), root(links, b));
            if pair.0 == UNKNOWN || pair.1 == UNKNOWN { return false; }
            if !seen.insert(pair) { continue; }
            let (left, right) = (&self.terms.at(pair.0), &self.terms.at(pair.1));
            if left.name == "?" || left.name != right.name || left.args.len() != right.args.len() {
                return false;
            }
            pending.extend(left.args.iter().copied().zip(right.args.iter().copied()));
        }
        true
    }

    #[cfg(not(rv_scanner))]
    fn mismatch_names(&self, links: &[Id], outer: (Id, Id), inner: (Id, Id)) -> (String, String) {
        // For records preserve context if both sides fit. Otherwise print
        // the actual conflicting fields rather than two identical outlines.
        if outer != inner {
            if let (Some(a), Some(b)) = (self.show(links, outer.0, &mut 192), self.show(links, outer.1, &mut 192)) {
                return (a, b);
            }
        }
        (self.describe(links, inner.0), self.describe(links, inner.1))
    }

    // Compare two fully substituted declaration types. Host types remain
    // opaque. Ignore those leaves while checking the known structure.
    #[cfg(not(rv_scanner))]
    pub fn mismatch(&self, expected: Id, actual: Id) -> Option<(String, String)> {
        let mut queue = vec![(expected, actual)];
        let mut seen = HashSet::new();
        while let Some((a, b)) = queue.pop() {
            if a == b || a == UNKNOWN || b == UNKNOWN || !seen.insert((a, b)) {
                continue;
            }
            let lhs = &self.terms.at(a);
            let rhs = &self.terms.at(b);
            if lhs.name != rhs.name || lhs.args.len() != rhs.args.len() {
                let links: Vec<_> = (0..self.terms.len() as Id).collect();
                return Some(self.mismatch_names(&links, (expected, actual), (a, b)));
            }
            queue.extend(lhs.args.iter().copied().zip(rhs.args.iter().copied()));
        }
        None
    }

    // A caller may need several related types before final checking.
    // Resolve them from a single snapshot of the constraints so far.
    pub fn inferred(&mut self, resolve: impl Fn(&mut Graph, usize, Id, &Read) -> Id) -> Vec<Id> {
        self.solve(resolve).links
    }

    fn solve(&mut self, resolve: impl Fn(&mut Graph, usize, Id, &Read) -> Id) -> Solution {
        let mut solution = solve_types(&self.terms, &self.edges);
        // Merge unresolved projections with named fields in source order.
        // Each successful read retires its edge permanently. Forward the
        // value to later reads in this pass, even across .field[0]?.next.
        // Replay the original constraints to preserve diagnostic locations
        // and resolve structural dependencies on a later call or annotation.
        let mut fields = std::mem::take(&mut self.deferred_fields);
        while !fields.is_empty() || !solution.waiting.is_empty() {
            // The graph owns field names and the resolver can add terms or
            // nested reads. Only their indices cross the compiler boundary.
            #[cfg(not(rv_scanner))]
            let mut visit = |edge: usize, named: Option<(Id, &Read)>| {
                let (receiver, field) = match named {
                    Some((id, name)) => (id, Some(name)),
                    None => (self.edges[edge].actual, None),
                };
                let source = root(&solution.links, receiver);
                if source == UNKNOWN || self.terms.at(source).name == "?" {
                    return None;
                }
                let position = self.positions[edge];
                self.projection_site = position;
                let value = match field {
                    Some(name) => resolve(self, position, source, name),
                    None => self.edges[edge].access.select(&self.terms.at(source)),
                };
                let read = &mut self.edges[edge];
                read.actual = value;
                read.access = Projection::Direct;
                if value == UNKNOWN {
                    return Some(UNKNOWN);
                }
                let links = &mut solution.links;
                links.extend(links.len() as Id..self.terms.len() as Id);
                let target = root(links, read.expected);
                if self.terms.at(target).name == "?" {
                    links[target as usize] = root(links, value);
                }
                Some(value)
            };
            #[cfg(not(rv_scanner))]
            let changed = {
                let mut reads: Vec<_> = fields.drain(..)
                    .map(|(edge, source, name)| (edge, Some((source, name))))
                    .collect();
                reads.extend(solution.waiting.iter().map(|&index| (index as usize, None)));
                reads.sort_unstable_by_key(|read| read.0);
                let mut changed = false;
                for (edge, field) in reads {
                    match visit(edge, field.as_ref().map(|(id, name)| (*id, name))) {
                        None => {
                            if let Some((receiver, name)) = field {
                                fields.push((edge, receiver, name));
                            }
                        }
                        Some(UNKNOWN) => {}
                        Some(_) => changed = true,
                    }
                }
                changed
            };
            #[cfg(rv_scanner)]
            let changed = {
                use super::scanner::{rv_replay_deferred, rv_type_root, rv_ReadAction as Action, RvList};
                let links = RvList::new(std::mem::take(&mut solution.links));
                let waiting = RvList::new(std::mem::take(&mut solution.waiting));
                let (pass, links) = rv_replay_deferred(
                    links, fields.len() as u64, waiting, |i| fields[i as usize].0 as u64,
                    rv_type_root, |step| match step {
                        Action::v_Receiver(edge, field) => match field {
                            Some(i) => fields[i as usize].1,
                            None => self.constraints().p_edges.as_slice()[edge as usize].p_actual,
                        },
                        Action::v_Variable(id) => (self.terms.at(id).name == "?") as u64,
                        Action::v_Select(edge, field, source) => {
                            let position = self.constraints().p_sites.as_slice()[edge as usize] as usize;
                            self.projection_site = position;
                            match field {
                                Some(i) => resolve(self, position, source, &fields[i as usize].2),
                                None => self.constraints().p_edges.as_slice()[edge as usize]
                                    .p_access.select(&self.terms.at(source)),
                            }
                        }
                        Action::v_Retire(edge, value) => {
                            self.apply(0, Edit::v_Resolve(edge, value));
                            UNKNOWN
                        }
                        Action::v_Size => self.terms.len() as u64,
                        Action::v_Target(edge) => self.constraints().p_edges.as_slice()[edge as usize].p_expected,
                    },
                );
                solution.links = links.into_vec();
                // The retained indices are increasing. Compact in place
                // without cloning names or disturbing constraint order.
                let pending = pass.p_pending.into_vec();
                for (dest, index) in pending.iter().enumerate() {
                    fields.swap(dest, *index as usize);
                }
                fields.truncate(pending.len());
                pass.p_changed
            };
            // Resolving T::Item can expose another projection such as
            // S::Item inside its definition. Retain these new constraints
            // for the next pass, even when the outer value was a tuple.
            fields.append(&mut self.deferred_fields);
            if !changed {
                break;
            }
            solution = solve_types(&self.terms, &self.edges);
        }
        self.deferred_fields = fields;
        solution
    }

    pub fn finish(
        mut self,
        words: &[String],
        starts: &[usize],
        types: Option<&mut LocalTypes>,
        rules: &super::obligations::Rules,
        resolve: impl Fn(&mut Graph, usize, Id, &Read) -> Id,
        on_solved: impl FnOnce(&Graph, &[Id]),
    ) -> Vec<Issue> {
        #[cfg(rv_scanner)]
        let unconstrained = self.edges.as_ref().is_none_or(|table| table.p_edges.as_slice().is_empty());
        #[cfg(not(rv_scanner))]
        let unconstrained = self.edges.is_empty();
        #[cfg(rv_scanner)]
        let complete = self.inferred.as_ref().is_none_or(|needs| {
            needs.p_requests.as_slice().is_empty() && needs.p_literals.as_map().is_empty()
        });
        #[cfg(not(rv_scanner))]
        let complete = self.inferred.as_ref().is_none_or(Vec::is_empty) && self.empty_options.is_empty();
        if unconstrained && complete && self.requirements.is_empty() && self.bit_casts.is_empty()
            && self.notes.is_empty() && self.bounds.is_empty()
            && self.expansion_limit.is_none() && self.discarded.as_ref().is_none_or(Vec::is_empty)
            && self.locals.as_ref().is_none_or(|locals| locals.values().all(|&id| id == UNKNOWN)) {
            return vec![];
        }
        let solution = self.solve(resolve);
        if let Some(name) = &self.expansion_limit {
            #[cfg(rv_scanner)]
            let (offset, title) = super::scanner::rv_alias_limit(
                name.clone(), words.len() as u64, |i| words[i as usize] == *name,
                |pos| starts.get(pos as usize).map(|&offset| offset as u64),
            );
            #[cfg(not(rv_scanner))]
            let (offset, title) = {
                let pos = words.iter().position(|word| word == name).unwrap_or(0);
                (starts.get(pos).copied().unwrap_or_default() as u64, format!("type alias `{name}` is too complex to expand\n  = split the expansion into named record types"))
            };
            return vec![Issue {
                offset: offset as usize, code: "E0275", title,
                call: None, hint: None,
            }];
        }
        let Solution { links, conflicts, .. } = solution;
        on_solved(&self, &links);
        if let (Some(types), Some(locals)) = (types, self.locals.as_ref()) {
            #[cfg(rv_scanner)]
            types.extend(locals.iter().filter_map(|(&pos, &id)| {
                let (offset, ty) = super::scanner::rv_binding_hint(
                    pos as u64, id, |i| starts.get(i as usize).map(|&x| x as u64),
                    |id| self.render(Some(&links), id), super::modules::display,
                )?;
                Some((offset as usize, ty))
            }));
            #[cfg(not(rv_scanner))]
            for (&pos, &id) in locals {
                if id == UNKNOWN { continue; }
                let Some(&offset) = starts.get(pos) else { continue };
                let Some(ty) = self.show(&links, id, &mut 192) else { continue };
                // Opaque leaves and unsolved placeholders are never type hints.
                if !ty.split(|c: char| !c.is_alphanumeric() && c != '_').any(|part| part == "_") {
                    types.insert(offset, super::modules::display(ty));
                }
            }
        }
        let mut issues: Vec<_> = conflicts
            .into_iter()
            .filter_map(|(edge, left, right)| {
                #[cfg(rv_scanner)]
                let (pos, a, b, direct) = {
                    let table = self.constraints();
                    let row = table.p_edges.as_slice()[edge];
                    (table.p_sites.as_slice()[edge] as usize, root(&links, row.p_expected),
                     root(&links, row.p_actual), matches!(row.p_access, Projection::v_Direct))
                };
                #[cfg(not(rv_scanner))]
                let (pos, a, b, direct) = {
                    let row = &self.edges[edge];
                    (self.positions[edge], root(&links, row.expected), root(&links, row.actual),
                     matches!(row.access, Projection::Direct))
                };
                let offset = *starts.get(pos)?;
                let call = self
                    .calls
                    .get(&edge)
                    .map(|&(site, declaration)| (starts[site], declaration));
                #[cfg(rv_scanner)]
                let (title, hint) = {
                    use super::scanner::{rv_conflict_report, rv_ConflictEdit as Edit, rv_ConflictSite};
                    let site = rv_ConflictSite {
                        p_roots: (a, b), p_parts: (left, right),
                        p_direct: direct,
                        p_pair: self.map_pairs.contains(&left),
                        p_discarded: self.constraints().p_discarded.as_map().get(&(edge as u64)).copied(),
                        p_semicolon: pos.checked_sub(1)
                            .filter(|&pos| words[pos] == ";").map(|pos| starts[pos] as u64),
                        p_payload: self.terms.at(right).args.first().copied(),
                    };
                    let (title, edit) = rv_conflict_report(
                        site, self.terms.at(left).name.into(), self.terms.at(right).name.into(),
                        |id| self.terms.at(id).record,
                        |id| self.render(Some(&links), id),
                        |id| self.outline(Some(&links), id),
                        |x, y| self.same_type(&links, x, y),
                    );
                    let hint = match edit {
                        Edit::v_Keep => None,
                        Edit::v_Propagate => Some(Hint::Propagate),
                        Edit::v_Remove(offset) => Some(Hint::RemoveSemicolon(offset as usize)),
                    };
                    (title, hint)
                };
                #[cfg(not(rv_scanner))]
                let (title, hint) = {
                    let recursive = self.terms.at(left).name == "?" || self.terms.at(right).name == "?";
                    let result = self.terms.at(right).name == "result";
                    let outer = if direct
                        && (self.records.contains(&a) && self.records.contains(&b) || result && b != right)
                    {
                        (a, b)
                    } else {
                        (left, right)
                    };
                    let (expected, found) = self.mismatch_names(&links, outer, (left, right));
                    let discarded = self.implicit_units.get(&edge);
                    let hint = if let Some(&id) = discarded {
                        pos.checked_sub(1)
                            .filter(|&pos| words[pos] == ";" && id != UNKNOWN && self.same_type(&links, a, id))
                            .map(|pos| Hint::RemoveSemicolon(starts[pos]))
                    } else if result && (a, b) == (left, right)
                        && self.terms.at(right).args.first()
                            .is_some_and(|&payload| self.same_type(&links, payload, left))
                    {
                        Some(Hint::Propagate)
                    } else {
                        None
                    };
                    let title = if recursive {
                        "cannot infer a finite type because this type would contain itself".into()
                    } else if expected.parse::<u32>().is_ok() && found.parse::<u32>().is_ok() {
                        format!("expected array length {expected}, found {found}")
                    } else if self.terms.at(left).name == "sdk.Future" {
                        format!("`await_rust` expects a future, found `{found}`")
                    } else if self.terms.at(right).name == "sdk.Future" {
                        format!("expected `{expected}`, found `{found}`\n  = wrap the SDK call in `await_rust(...)`")
                    } else if self.map_pairs.contains(&left) {
                        format!("a map comprehension needs a (key, value) pair, found `{found}`")
                    } else if discarded.is_some() {
                        format!("expected `{expected}`, found `unit` because this block can finish without a value")
                    } else {
                        format!("expected `{expected}`, found `{found}`")
                    };
                    (title, hint)
                };
                Some(Issue { call, offset, code: "E0308", hint, title })
            })
            .collect();
        // A local or the result of a generic call may acquire its source
        // type only after solving. The backend checks opaque host values.
        #[cfg(rv_scanner)]
        if !self.bit_casts.is_empty() {
            let casts = super::scanner::rv_cast_reports(
                self.bit_casts.len() as u64, 64usize.saturating_sub(issues.len()) as u64,
                |i| {
                    let (pos, source, target) = self.bit_casts[i as usize];
                    (pos as u64, root(&links, source), root(&links, target))
                },
                |id| self.terms.at(id).name.into(),
                super::scanner::rv_check_bit_cast,
            );
            for (pos, title) in casts.into_vec() {
                issues.push(Issue {
                    offset: starts[pos as usize], call: None, hint: None, code: "E0308", title,
                });
            }
        }
        #[cfg(not(rv_scanner))]
        for &(pos, source, target) in &self.bit_casts {
            if issues.len() >= 64 { break; }
            let input = root(&links, source);
            if input == UNKNOWN || self.terms.at(input).name == "?" { continue; }
            let to = self.terms.at(root(&links, target)).name;
            let from = self.terms.at(input).name;
            if let Err(title) = super::integers::check_bit_cast(to, from) {
                issues.push(Issue {
                    offset: starts[pos], call: None, hint: None, code: "E0308", title,
                });
            }
        }
        for &(pos, id, requirement) in &self.requirements {
            if issues.len() >= 64 {
                break;
            }
            let actual = root(&links, id);
            if actual == UNKNOWN || self.terms.at(actual).name == "?" {
                continue;
            }
            let term = &self.terms.at(actual);
            #[cfg(rv_scanner)]
            {
                use super::scanner::{rv_operand_report, rv_OperandFailure as Failure, rv_OperandSite};
                let index = match requirement {
                    Requirement::ArrayIndex(index) if term.name == "array" => term.args.get(1)
                        .and_then(|n| self.terms.at(root(&links, *n)).name.parse().ok())
                        .map(|length| (index, length)),
                    _ => None,
                };
                let exit = match requirement {
                    Requirement::Payload { exit, local } => {
                        let id = root(&links, exit);
                        Some((id, self.terms.at(id).name.to_owned(), local))
                    }
                    _ => None,
                };
                let site = rv_OperandSite {
                    p_id: actual, p_kind: term.name.to_owned(), p_arity: term.args.len() as u64,
                    p_view: view_index(term.name).is_some(), p_inferred: self.inferred.is_some(),
                    p_equality: matches!(requirement, Requirement::Equality), p_index: index, p_exit: exit,
                };
                let report = rv_operand_report(
                    requirement.operation(), site,
                    |bound| self.parameters.get(&actual).map(|param| rules.parameter_problem(param, &bound)),
                    |bound| {
                        let (part, _, reason) = rules.failure(
                            &self.terms, &links, &self.parameters, &self.instances, actual, &bound,
                        )?;
                        Some((part, reason, self.parameters.contains_key(&part),
                            rules.declared(self.terms.at(part).name)))
                    },
                    |id| self.describe(&links, id),
                );
                let Some((failure, title)) = report else { continue };
                let code = match failure {
                    Failure::v_Arguments => "E0057",
                    Failure::v_Callable => "E0618",
                    Failure::v_Field => "E0609",
                    Failure::v_Index => "E0608",
                    Failure::v_Comparison => "E0369",
                    Failure::v_Bound => "E0277",
                };
                issues.push(Issue { offset: starts[pos], call: None, hint: None, code, title });
            }
            #[cfg(not(rv_scanner))]
            {
                if let Requirement::ArrayIndex(index) = requirement {
                    if term.name == "array" {
                        if let Some(size) = term.args.get(1).and_then(|n|
                            self.terms.at(root(&links, *n)).name.parse::<u64>().ok())
                        {
                            if index >= size {
                                issues.push(Issue {
                                    offset: starts[pos], call: None, hint: None, code: "E0608",
                                    title: format!("array index {index} is out of bounds for length {size}"),
                                });
                            }
                        }
                    }
                    continue;
                }
                if let (Some(parameter), Some(needed)) = (self.parameters.get(&actual), requirement.bound()) {
                    let problem = rules.parameter_problem(parameter, needed).or_else(|| match requirement {
                        Requirement::Field(Field::Signed) => rules.parameter_problem(parameter, "show"),
                        _ => None,
                    });
                    if let Some(title) = problem {
                        issues.push(Issue {
                            offset: starts[pos], call: None, hint: None,
                            code: "E0277", title,
                        });
                    }
                    continue;
                }
                if self.inferred.is_some() && requirement.structural(term) {
                    let equality = matches!(requirement, Requirement::Equality);
                    let bound = if equality { "eq" } else { "<=" };
                    let Some((part, _, reason)) = rules.failure(&self.terms, &links, &self.parameters, &self.instances, actual, bound)
                        else { continue };
                    let title = if self.parameters.contains_key(&part) {
                        reason
                    } else {
                        let found = self.describe(&links, part);
                        let mut message = if equality {
                            format!("equality requires a comparable type, found `{found}`")
                        } else {
                            format!("{reason}, found `{found}`")
                        };
                        if part != actual {
                            message.push_str(&format!(" inside `{}`", self.describe(&links, actual)));
                        }
                        if equality && rules.declared(self.terms.at(part).name) {
                            message.push_str("\n  = add `eq` before the declaration if all its fields support equality");
                        }
                        message
                    };
                    issues.push(Issue {
                        offset: starts[pos], call: None, hint: None,
                        code: if self.parameters.contains_key(&part) { "E0277" } else { "E0369" }, title,
                    });
                    continue;
                }
                let mut problem = requirement.problem(term);
                let mut culprit = actual;
                if let Requirement::Payload { exit, local } = requirement {
                    let target = root(&links, exit);
                    let kind = self.terms.at(target).name;
                    if problem.is_none() && target != UNKNOWN && kind != "?" && kind != term.name {
                        if !local {
                            culprit = target;
                        }
                        {
                            problem = Some(match (local, term.name) {
                                (true, "option") => "try result needs a result before ?",
                                (true, _) => "try option needs an option before ?",
                                (false, "option") => "`?` on an option needs an option return type or `try option`",
                                (false, _) => "`?` on a result needs a result return type or `try result`",
                            });
                        }
                    }
                }
                if let Some(problem) = problem {
                    let found = self.describe(&links, culprit);
                    issues.push(Issue {
                        offset: starts[pos],
                        call: None,
                        hint: None,
                        code: match requirement {
                            Requirement::Call(_) if term.name == "fn" => "E0057",
                            Requirement::Call(_) => "E0618",
                            Requirement::Tuple(_) => "E0609",
                            Requirement::Index | Requirement::Slice => "E0608",
                            _ => "E0277",
                        },
                        title: match requirement {
                            Requirement::Call(n) if term.name == "fn" => {
                                let expected = super::declarations::arguments(term.args.len().saturating_sub(1));
                                format!("{problem} expects {expected}, got {n}")
                            }
                            Requirement::Tuple(index) => format!("{problem} `.{index}` on `{found}`"),
                            Requirement::Payload { .. } if term.name == "sdk.Future" => {
                                format!("{problem}, found `{found}`\n  = wrap the SDK call in `await_rust(...)` before `?`")
                            }
                            _ => format!("{problem}, found `{found}`"),
                        },
                    });
                }
            }
        }
        #[cfg(rv_scanner)]
        if !self.bounds.is_empty() {
            let mut calls = self.calls.iter();
            let reports = super::scanner::rv_bound_reports(
                self.bounds.len() as u64, 64usize.saturating_sub(issues.len()) as u64,
                |i| {
                    let (site, id, bound, _) = &self.bounds[i as usize];
                    (*site as u64, *id, bound.clone())
                },
                |id, bound| rules.failure(&self.terms, &links, &self.parameters, &self.instances, id, &bound),
                |id| self.parameters.contains_key(&id),
                |id| self.describe(&links, id),
                || calls.next().map(|(&edge, &(site, _))| {
                    let table = self.constraints();
                    (edge as u64, site as u64, table.p_edges.as_slice()[edge].p_expected,
                     table.p_sites.as_slice()[edge])
                }),
            );
            for (i, pos, title) in reports.into_vec() {
                let (site, _, _, definition) = &self.bounds[i as usize];
                issues.push(Issue {
                    offset: starts[pos as usize],
                    call: definition.map(|def| (starts[*site], def)),
                    hint: None,
                    code: "E0277",
                    title,
                });
            }
        }
        #[cfg(not(rv_scanner))]
        for (site, id, bound, definition) in &self.bounds {
            if issues.len() >= 64 { break; }
            let Some((part, bound, reason)) = rules.failure(&self.terms, &links, &self.parameters, &self.instances, *id, bound) else {
                continue;
            };
            let found = self.describe(&links, part);
            let title = if self.parameters.contains_key(&part) {
                reason
            } else if reason == "the trait bound" {
                format!("the trait bound `{found}: {bound}` is not satisfied")
            } else {
                format!("{reason}, found `{found}`")
            };
            let pos = self.edges.iter().enumerate().find_map(|(i, edge)| {
                (edge.expected == *id && self.calls.get(&i).is_some_and(|c| c.0 == *site))
                    .then_some(self.positions[i])
            }).unwrap_or(*site);
            issues.push(Issue {
                offset: starts[pos],
                call: definition.map(|def| (starts[*site], def)),
                hint: None,
                code: "E0277",
                title,
            });
        }
        if self.notes.is_empty() && issues.is_empty() {
            self.check_holes(&links, words);
        }
        for (pos, code, title) in self.notes {
            if let Some(&offset) = starts.get(pos) {
                issues.push(Issue {
                    offset,
                    call: None,
                    code,
                    title,
                    hint: None,
                });
            }
        }
        #[cfg(rv_scanner)]
        if issues.len() > 1 {
            let order = super::scanner::rv_diagnostic_order(issues.len() as u64,
                |i| issues[i as usize].offset as u64);
            issues = order.into_vec().into_iter().map(|i| {
                let issue = &mut issues[i as usize];
                Issue { title: std::mem::take(&mut issue.title), ..*issue }
            }).collect();
        }
        #[cfg(not(rv_scanner))]
        {
            issues.sort_by_key(|issue| issue.offset);
            issues.dedup_by_key(|issue| issue.offset);
            issues.truncate(64);
        }
        for issue in &mut issues {
            issue.title = super::modules::display(std::mem::take(&mut issue.title));
        }
        issues
    }
}
