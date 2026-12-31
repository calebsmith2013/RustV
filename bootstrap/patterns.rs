// SPDX-License-Identifier: GPL-3.0-only
//! Shared pattern syntax and coverage for match, conditional bindings and let-else.
#[cfg(rv_scanner)]
use super::syntax;
#[cfg(not(rv_scanner))]
use super::integer_value;
use super::{Binding, Declarations, Fields, FlowOp, Parser, Result, Scope};
use super::super::{constants::Value, inference::Id, integers::Integer as Width};
use std::collections::{BTreeMap, BTreeSet};

#[path = "list_patterns.rs"]
mod lists;
#[path = "pattern_types.rs"]
mod typing;
#[path = "pattern_matrix.rs"]
pub(super) mod matrix;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Case {
    Any,
    Binding(String),
    Capture(String, Box<Case>),
    Text(String),
    List(lists::List),
    Bool(bool),
    // Inclusive, normalized bounds. i128 holds every integer domain.
    Integer {
        width: Width,
        start: i128,
        end: i128,
    },
    Unit(String),
    Tuple(Vec<Case>),
    Positional(String, Vec<Case>),
    Named(String, BTreeMap<String, Case>, bool),
}

impl Case {
    // An alias preserves the entire matched value without changing which
    // inputs a pattern accepts. Coverage and guard precedence see the shape.
    fn shape(&self) -> &Self {
        if let Self::Capture(_, pattern) = self { pattern } else { self }
    }

    #[cfg(not(rv_scanner))]
    fn family(&self) -> Option<String> {
        Some(match self {
            Self::Capture(_, pattern) => return pattern.family(),
            Self::Any | Self::Binding(_) => return None,
            Self::Text(_) => "text",
            Self::List(_) => "list",
            Self::Tuple(_) => "tuple",
            Self::Bool(_) => "bool",
            Self::Integer { width, .. } => width.name,
            Self::Unit(name) | Self::Positional(name, _) | Self::Named(name, _, _) => {
                match name.as_str() {
                    "Result::Ok" | "Result::Err" => "result",
                    "Option::Some" | "Option::None" => "option",
                    _ => "named",
                }
            }
        }.into())
    }

    #[cfg(not(rv_scanner))]
    fn irrefutable(&self) -> bool {
        match self {
            Self::Capture(_, pattern) => pattern.irrefutable(),
            Self::Any | Self::Binding(_) => true,
            Self::List(pattern) => pattern.any_length(),
            Self::Tuple(items) => items.iter().all(Self::irrefutable),
            // Qualified records also contain :: in their lowered paths.
            // Only a variant has the generated ::v_ component.
            Self::Named(tag, fields, _) if !tag.contains("::v_") => {
                fields.values().all(Self::irrefutable)
            }
            _ => false,
        }
    }

    // Aliases, field order and integer spelling cannot affect coverage.
    #[cfg(not(rv_scanner))]
    fn covers(&self, other: &Self) -> bool {
        match (self.shape(), other.shape()) {
            (Self::Any | Self::Binding(_), _) => true,
            (Self::List(a), Self::List(b)) => a.covers(b),
            (Self::Tuple(a), Self::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.covers(y))
            }
            (
                Self::Integer {
                    width: a,
                    start,
                    end,
                },
                Self::Integer {
                    width: b,
                    start: lo,
                    end: hi,
                },
            ) => a == b && start <= lo && end >= hi,
            (Self::Positional(a, fields), Self::Positional(b, rest)) => {
                a == b
                    && fields.len() == rest.len()
                    && fields.iter().zip(rest).all(|(x, y)| x.covers(y))
            }
            (Self::Named(a, fields, _), Self::Named(b, rest, _)) => {
                a == b
                    && fields
                        .iter()
                        .all(|(name, child)| child.covers(rest.get(name).unwrap_or(&Self::Any)))
            }
            (a, b) => a == b,
        }
    }

    #[cfg(not(rv_scanner))]
    fn render<'a>(&'a self, special: &mut impl FnMut(&'a Case) -> String) -> String {
        match self {
            Self::Any => "_".into(),
            Self::Binding(name) => format!("p_{name}"),
            Self::Capture(name, pattern) => format!("p_{name} @ {}", pattern.render(special)),
            Self::Text(_) | Self::List(_) => special(self),
            Self::Bool(value) => value.to_string(),
            Self::Integer { width, start, end } => {
                let ty = width.host();
                if start == end {
                    format!("{start}{ty}")
                } else {
                    format!("{start}{ty}..={end}{ty}")
                }
            }
            Self::Unit(tag) => tag.clone(),
            Self::Tuple(items) => {
                let fields: String = items.iter().map(|item| format!("{},", item.render(special))).collect();
                format!("({fields})")
            }
            Self::Positional(tag, items) => {
                let parts: Vec<_> = items.iter().map(|item| item.render(special)).collect();
                format!("{tag}({})", parts.join(", "))
            }
            Self::Named(tag, fields, rest) => {
                let mut parts = Vec::new();
                for (name, case) in fields {
                    let field = format!("p_{name}");
                    let code = case.render(special);
                    parts.push(if code == field {
                        field
                    } else {
                        format!("{field}: {code}")
                    });
                }
                if *rest {
                    parts.push("..".into());
                }
                format!("{tag} {{ {} }}", parts.join(", "))
            }
        }
    }

    // A top-level String can be matched through as_str. Nested strings
    // require an equality test before evaluating the caller's guard.
    #[cfg(not(rv_scanner))]
    fn lower(&self) -> (String, Vec<String>) {
        if let Self::Text(literal) = self {
            return (literal.clone(), Vec::new());
        }
        let mut tests = Vec::new();
        let pattern = self.render(&mut |item| {
            let Self::Text(literal) = item else { unreachable!() };
            let name = format!("pattern_text_{}", tests.len());
            tests.push(format!("String::as_str(&{name}) == {literal}"));
            name
        });
        (pattern, tests)
    }

    #[cfg(not(rv_scanner))]
    fn test(&self, names: &BTreeSet<String>, value: String) -> String {
        if self.needs_extraction() {
            let bindings = lists::tuple(names);
            let test = self.extract(names, "pattern_subject");
            return format!("Option::Some({bindings}) = ({{ let pattern_subject = &({value}); {test} }})");
        }
        let (pattern, tests) = self.lower();
        if matches!(self, Self::Text(_)) {
            return format!("{pattern} = String::as_str(&({value}))");
        }
        if tests.is_empty() {
            return format!("{pattern} = ({value})");
        }
        let tuple = names
            .iter()
            .map(|name| format!("p_{name},"))
            .collect::<String>();
        let condition = tests.join(" && ");
        format!("Option::Some(({tuple})) = (match {value} {{ {pattern} if {condition} => Option::Some(({tuple})), _ => Option::None }})")
    }
}

// Keep the source-order history in RustV. A parse error ends this match,
// so a failed observation never needs to restore a previous snapshot.
#[cfg(rv_scanner)]
#[derive(Default)]
struct Coverage {
    family: Option<String>,
    complete: bool,
    levels: Option<syntax::RvList<syntax::rv_MatchLevel>>,
    projected: bool,
}

#[cfg(rv_scanner)]
impl Coverage {
    fn observe(&mut self, case: &Case, guarded: bool) -> Result<()> {
        let levels = self.levels.take().unwrap_or_else(|| syntax::RvList::new(Vec::new()));
        let tree = case.match_tree();
        self.projected = self.projected || syntax::rv_binding_projected(tree.clone());
        let levels = syntax::rv_history_observe(levels, tree, guarded)?;
        let root = &levels.as_slice()[0];
        self.complete = root.p_complete;
        self.family = Some(root.p_family.clone());
        self.levels = Some(levels);
        Ok(())
    }

    fn check(&self, declarations: &mut Declarations, pos: usize) -> Result<()> {
        let levels = self.levels.as_ref().ok_or("match needs an unconditional arm")?;
        let checks = syntax::rv_history_check(levels.clone(), 0)?;
        for (owner, variants) in checks.into_vec() {
            declarations.exhaustive(pos, &owner, variants.into_vec().into_iter().collect());
        }
        Ok(())
    }

    fn check_projected(&self) -> Result<()> {
        if let Some(levels) = &self.levels {
            syntax::rv_history_projected(levels.clone())?;
        }
        Ok(())
    }
}
// Record only unconditional coverage. A guard can fail, so a later
// alternative is free to retry it with bindings from different fields.
#[cfg(not(rv_scanner))]
#[derive(Default)]
struct Coverage {
    family: Option<String>,
    complete: bool,
    booleans: [bool; 2],
    literals: BTreeSet<String>,
    lists: Vec<lists::List>,
    // Disjoint, non-adjacent inclusive intervals, keyed by their lower bound.
    ranges: BTreeMap<i128, i128>,
    // Some / None or Ok / Err, with each payload checked independently.
    branches: [Option<Box<Self>>; 2],
    named: BTreeMap<String, VariantCoverage>,
    tuple: Option<(usize, VariantCoverage)>,
}

#[cfg(not(rv_scanner))]
#[derive(Default)]
struct VariantCoverage {
    // A single payload has the same coverage rules as a top-level value.
    // Keep the full patterns only when several fields must match together.
    payload: Option<Box<Coverage>>,
    patterns: Vec<Case>,
}

#[cfg(not(rv_scanner))]
impl VariantCoverage {
    fn is_empty(&self) -> bool {
        self.payload.is_none() && self.patterns.is_empty()
    }

    fn observe(&mut self, case: &Case, guarded: bool) -> Result<()> {
        if let Case::Positional(_, fields) | Case::Tuple(fields) = case {
            if let [child] = fields.as_slice() {
                if !guarded || self.payload.is_some() {
                    self.payload
                        .get_or_insert_with(Box::default)
                        .observe(child, guarded)?;
                }
                return Ok(());
            }
        }
        if self.patterns.iter().any(|other| other.covers(case)) {
            return Err(UNREACHABLE.into());
        }
        if !guarded {
            self.patterns.push(case.clone());
        }
        Ok(())
    }
}

const UNREACHABLE: &str = "duplicate or unreachable match arm";

#[cfg(not(rv_scanner))]
impl Coverage {
    fn range(&mut self, width: Width, mut start: i128, mut end: i128, guarded: bool) -> Result<()> {
        if let Some((&lo, &hi)) = self.ranges.range(..=start).next_back() {
            if hi >= end {
                return Err(UNREACHABLE.into());
            }
            if !guarded && hi + 1 >= start {
                self.ranges.remove(&lo);
                start = lo;
            }
        }
        if !guarded {
            // Source bounds fit in 64 bits. The extra bit for the
            // adjacency test is safe even at the ends of either domain.
            while let Some((&lo, &hi)) = self.ranges.range(start..=end + 1).next() {
                self.ranges.remove(&lo);
                end = end.max(hi);
            }
            self.ranges.insert(start, end);
            self.complete = (start, end) == width.bounds();
        }
        Ok(())
    }

    fn branch(&mut self, index: usize, payload: &Case, guarded: bool) -> Result<()> {
        let entry = &mut self.branches[index];
        if !guarded || entry.is_some() {
            entry
                .get_or_insert_with(Box::default)
                .observe(payload, guarded)?;
            self.complete = self
                .branches
                .iter()
                .all(|b| b.as_ref().is_some_and(|c| c.complete));
        }
        Ok(())
    }

    fn observe(&mut self, case: &Case, guarded: bool) -> Result<()> {
        if let Some(kind) = case.family() {
            if self.family.as_ref().is_some_and(|prior| prior != &kind) {
                return Err("expected a matching literal or variant in this match".into());
            }
            self.family = Some(kind);
        }
        if self.complete {
            return Err(UNREACHABLE.into());
        }
        match case {
            Case::Capture(_, pattern) => return self.observe(pattern, guarded),
            Case::Any | Case::Binding(_) => self.complete = !guarded,
            Case::Bool(value) => {
                let slot = usize::from(*value);
                if self.booleans[slot] {
                    return Err(UNREACHABLE.into());
                }
                self.booleans[slot] = !guarded;
                self.complete = self.booleans == [true, true];
            }
            Case::Text(text) => {
                if self.literals.contains(text) {
                    return Err(UNREACHABLE.into());
                }
                if !guarded {
                    self.literals.insert(text.clone());
                }
            }
            Case::List(pattern) => self.observe_list(pattern, guarded)?,
            Case::Tuple(items) => {
                let (length, coverage) = self.tuple.get_or_insert_with(|| (items.len(), VariantCoverage::default()));
                if items.len() != *length {
                    return Err(format!("expected a tuple pattern with {length} fields, got {}", items.len()));
                }
                coverage.observe(case, guarded)?;
                self.complete = !guarded && case.irrefutable();
            }
            Case::Integer { width, start, end } => self.range(*width, *start, *end, guarded)?,
            Case::Unit(name) if name == "Option::None" => self.branch(1, &Case::Any, guarded)?,
            Case::Positional(name, fields) if matches!(self.family.as_deref(), Some("option" | "result")) => {
                self.branch(usize::from(name == "Result::Err"), &fields[0], guarded)?;
            }
            Case::Unit(name) | Case::Positional(name, _) | Case::Named(name, _, _) => {
                self.named
                    .entry(name.clone())
                    .or_default()
                    .observe(case, guarded)?;
                self.complete = !guarded && case.irrefutable();
            }
        }
        Ok(())
    }

    fn check_named(&self, declarations: &mut Declarations, pos: usize) -> Result<()> {
        let mut owner = None;
        let mut covered = BTreeSet::new();
        for (tag, cases) in &self.named {
            let Some(tag) = tag.strip_prefix("rv_") else {
                continue;
            };
            let (name, variant) = tag.split_once("::v_").unwrap_or((tag, ""));
            if owner.replace(name).is_some_and(|prev| prev != name) {
                return Err("all patterns in a match must use the same type".into());
            }
            if cases.is_empty() || self.complete {
                continue;
            }
            covered.insert(variant.to_owned());

            if let Some(payload) = &cases.payload {
                payload.check(declarations, pos)?;
            }
        }
        if let Some(name) = owner.filter(|_| !self.complete) {
            declarations.exhaustive(pos, name, covered);
        }
        Ok(())
    }

    fn check(&self, declarations: &mut Declarations, pos: usize) -> Result<()> {
        if self.family.as_deref() == Some("named") {
            if !self.complete && self.named.values().all(VariantCoverage::is_empty) {
                return Err("match needs an unconditional arm".into());
            }
            return self.check_named(declarations, pos);
        }
        if self.complete {
            return Ok(());
        }
        match self.family.as_deref() {
            Some("tuple") => {
                let (_, coverage) = self.tuple.as_ref().unwrap();
                if coverage.is_empty() {
                    return Err("match needs an unconditional arm".into());
                }
                // Multi-field combinations are checked after collecting declarations.
                if let Some(child) = &coverage.payload { child.check(declarations, pos)?; }
                Ok(())
            }
            Some("text") => Err("text matches require a final _ arm".into()),
            Some("list") => Err("list match has a gap. Add a final _ arm or cover every length".into()),
            Some("int" | "i64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32") => {
                Err("integer match has a gap. Add a final _ arm or cover every value".into())
            }
            Some("bool") => {
                let missing = if self.booleans[0] { "true" } else { "false" };
                Err(format!("bool matches require both true and false or a final _ arm. Add an unconditional {missing} arm"))
            }
            Some("option" | "result") => {
                let [Some(left), Some(right)] = &self.branches else {
                    let missing = match (self.family.as_deref(), self.branches[0].is_some()) {
                        (Some("option"), true) => "none()",
                        (Some("option"), false) => "some(_)",
                        (_, true) => "err(_)",
                        (_, false) => "ok(_)",
                    };
                    return Err(format!("match requires ok/err or some/none arms. Add an unconditional {missing} arm"));
                };
                left.check(declarations, pos)?;
                right.check(declarations, pos)
            }
            _ => Err("match needs an unconditional arm".into()),
        }
    }
}

fn bind(names: &mut BTreeSet<String>, name: String) -> Result<Case> {
    if name == "_" {
        return Ok(Case::Any);
    }
    if !names.insert(name.clone()) {
        return Err(format!("duplicate binding {name}"));
    }
    Ok(Case::Binding(name))
}

fn bind_locals(scope: &mut Scope, names: BTreeSet<String>) -> Result<()> {
    for name in names {
        if scope
            .bindings
            .bind(name.clone(), Binding::v_Immutable)
            .is_some()
        {
            return Err(format!("duplicate binding {name}"));
        }
    }
    Ok(())
}

fn with_names(scope: &Scope, names: &BTreeSet<String>) -> Scope {
    let mut inner = scope.clone();
    for name in names {
        inner.bindings.define(name.clone(), Binding::v_Immutable, 0);
    }
    inner
}

// The collection is parsed after the pattern. Keep the pattern until
// we know the element type, before checking any guard or body.
#[cfg_attr(rv_scanner, derive(Clone))]
pub(super) struct LoopBinding {
    position: usize,
    end: usize,
    case: Case,
    code: String,
}

impl LoopBinding {
    pub(super) fn bind(self, parser: &mut Parser, scope: &mut Scope, input: Id) -> String {
        self.case.bind_types(parser, scope, self.position, input);
        parser.pattern_locals(self.position, self.end, scope);
        self.code
    }
}

struct Arm {
    choices: Vec<Case>,
    names: BTreeSet<String>,
    guard: Option<String>,
    body: String,
}

// Type inference, coverage and rendering consume the same projection.
// Keep child positions and the normalized host spelling of each literal.
#[cfg(rv_scanner)]
impl Case {
    fn push_part(&self, parts: &mut Vec<syntax::rv_MatchPart>) -> u64 {
        use syntax::rv_MatchPart::*;
        let part = match self {
            Self::Any => v_Any,
            Self::Binding(name) => v_Local(name.clone()),
            Self::Capture(name, inner) => v_Capture(name.clone(), inner.push_part(parts)),
            Self::Text(value) => v_Quoted(value.clone()),
            Self::Bool(bit) => v_Truth(*bit),
            Self::Integer { width, start, end } => {
                v_Range(start.to_string(), end.to_string(), width.host().into())
            }
            Self::Unit(tag) => v_Tag(tag.clone()),
            Self::List(list) => v_Slice(
                Self::push_items(&list.before, parts),
                list.rest.clone(),
                Self::push_items(&list.after, parts),
            ),
            Self::Tuple(items) => v_Tuple(Self::push_items(items, parts)),
            Self::Positional(tag, items) => v_Payload(tag.clone(), Self::push_items(items, parts)),
            Self::Named(tag, fields, rest) => {
                let items = fields.iter()
                    .map(|(name, item)| (name.clone(), item.push_part(parts)))
                    .collect();
                v_Named(tag.clone(), syntax::RvList::new(items), *rest)
            }
        };
        let index = parts.len() as u64;
        parts.push(part);
        index
    }

    fn push_items(items: &[Self], parts: &mut Vec<syntax::rv_MatchPart>) -> syntax::RvList<u64> {
        syntax::RvList::new(items.iter().map(|part| part.push_part(parts)).collect())
    }

    fn match_tree(&self) -> syntax::rv_MatchTree {
        let mut nodes = Vec::new();
        let root = self.push_part(&mut nodes);
        syntax::rv_MatchTree { p_nodes: syntax::RvList::new(nodes), p_root: root }
    }
}

#[cfg(rv_scanner)]
fn match_choices(choices: &[Case]) -> syntax::RvList<syntax::rv_MatchTree> {
    syntax::RvList::new(choices.iter().map(Case::match_tree).collect())
}

#[cfg(rv_scanner)]
fn lower_match(value: String, arms: Vec<Arm>, projected: bool) -> String {
    let rows = arms.into_iter().map(|arm| syntax::rv_MatchArm {
        p_choices: match_choices(&arm.choices),
        p_names: syntax::RvList::new(arm.names.into_iter().collect()),
        p_guard: arm.guard,
        p_body: arm.body,
    }).collect();
    if projected {
        syntax::rv_match_projected(value, syntax::RvList::new(rows))
    } else {
        syntax::rv_match_direct(value, syntax::RvList::new(rows))
    }
}

// An or-pattern shares one guard and body. For alternatives that test
// different nested strings, compute a flag per test on the borrowed input.
// Pairing each shape with its flag preserves left-to-right retries without
// copying a (potentially nested) guard or body into every alternative.
#[cfg(not(rv_scanner))]
fn lower_match(value: String, arms: Vec<Arm>, projected: bool) -> String {
    if projected { return lists::lower_match(value, arms); }
    let mut tests = Vec::new();
    let mut lowered = Vec::new();
    for arm in arms {
        let mut patterns = Vec::new();
        let mut conditions = Vec::new();
        for choice in &arm.choices {
            let (pattern, checks) = choice.lower();
            if arm.choices.len() > 1 && !checks.is_empty() {
                let test = format!("test_{}", tests.len());
                let condition = checks.join(" && ");
                tests.push(format!(
                    "{test}: matches!(&pattern_value, {pattern} if {condition})"
                ));
                patterns.push((choice.render(&mut |_| "_".into()), Some(test)));
            } else {
                patterns.push((pattern, None));
                conditions.extend(checks);
            }
        }
        conditions.extend(arm.guard);
        lowered.push((patterns, conditions, arm.body));
    }
    let mut output = if tests.is_empty() {
        format!("match {value} {{\n")
    } else {
        let fields = (0..tests.len())
            .map(|n| format!("test_{n}: bool,"))
            .collect::<String>();
        let initial = tests.join(", ");
        format!(
            "{{ let pattern_value = {value}; struct PatternTests {{ {fields} }}
            let pattern_tests = PatternTests {{ {initial} }};
            match (pattern_value, pattern_tests) {{\n"
        )
    };
    for (patterns, conditions, body) in lowered {
        let choices = patterns
            .into_iter()
            .map(|(pattern, test)| match test {
                Some(name) => format!("({pattern}, PatternTests {{ {name}: true, .. }})"),
                None if !tests.is_empty() => format!("({pattern}, _)"),
                None => pattern,
            })
            .collect::<Vec<_>>();
        output.push_str(&choices.join(" | "));
        if !conditions.is_empty() {
            output.push_str(" if ");
            output.push_str(&conditions.join(" && "));
        }
        output.push_str(" => ");
        output.push_str(&body);
    }
    output.push_str(if tests.is_empty() { "}\n" } else { "} }\n" });
    output
}

impl Parser {
    // Share offsets from the subject minimum with the coverage pass.
    // Widen only at the boundary with the seed's pattern representation.
    #[cfg(rv_scanner)]
    fn integer_pattern(&mut self, _token: String) -> Result<Case> {
        use syntax::rv_PatternNumber::*;
        let result = syntax::rv_pattern_integer(
            syntax::shared_tokens(self.words.all.clone()),
            (self.words.pos - 1) as u64,
            |name| match self.declarations.constants.get(&name) {
                None => v_Literal,
                Some(value) => syntax::rv_constant_pattern(value.clone()),
            },
        );
        let (kind, low, high) = self.pattern_result(result)?;
        let width = Width::named(&kind).expect("integer type from the RustV pattern parser");
        let minimum = width.bounds().0;
        Ok(Case::Integer {
            width,
            start: minimum + i128::from(low),
            end: minimum + i128::from(high),
        })
    }

    #[cfg(not(rv_scanner))]
    fn bound(&mut self, token: String) -> Result<(i128, Width)> {
        let negative = token == "-";
        let token = if negative { self.take()? } else { token };
        match self.declarations.constants.get(&token) {
            Some(Value::Integer(n, width)) if !negative => Ok((*n, *width)),
            Some(Value::Integer(n, kind)) if kind.signed && *n != kind.bounds().0 => Ok((-n, *kind)),
            Some(_) => Err(format!("expected an integer bound, got {token}")),
            None => integer_value(&token, negative),
        }
    }

    #[cfg(not(rv_scanner))]
    fn integer_pattern(&mut self, token: String) -> Result<Case> {
        let (start, width) = self.bound(token)?;
        let mut end = start;
        if self.at_range() {
            let exclusive = self.take()? == "..";
            let token = self.take()?;
            let (last, other_kind) = self.bound(token)?;
            if width != other_kind {
                return Err("range bounds must have the same integer type".into());
            }
            end = last - i128::from(exclusive);
            if end < start {
                return Err("empty integer range pattern".into());
            }
        }
        Ok(Case::Integer { width, start, end })
    }

    // Only the binding sites marked during parsing participate. A record
    // label can have exactly the same spelling as a different bound name.
    fn pattern_locals(&mut self, start: usize, end: usize, scope: &Scope) {
        if let Some(locals) = self.declarations.typing.graph.locals.as_mut() {
            for (&pos, id) in locals.range_mut(start..end) {
                if let Some(ty) = scope.bindings.ty(&self.words.all[pos]) { *id = *ty; }
            }
        }
    }

    fn pattern(&mut self, names: &mut BTreeSet<String>, depth: usize) -> Result<Case> {
        let token = self.take()?;
        self.pattern_from(token, names, depth)
    }

    fn pattern_from(
        &mut self,
        token: String,
        names: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<Case> {
        let pattern = self.pattern_atom(token, names, depth)?;
        self.pattern_capture(pattern, names)
    }

    // Keep the error location even when the last token belongs to the
    // enclosing interpolation or the parser has already consumed EOF.
    #[cfg(rv_scanner)]
    fn pattern_result<T>(&mut self, result: std::result::Result<(u64, T), (u64, String)>) -> Result<T> {
        match result {
            Ok((next, value)) => {
                self.words.pos = next as usize;
                Ok(value)
            }
            Err((next, error)) => {
                self.words.pos = next as usize;
                Err(error)
            }
        }
    }

    #[cfg(rv_scanner)]
    fn pattern_capture(&mut self, pattern: Case, names: &mut BTreeSet<String>) -> Result<Case> {
        let result = syntax::rv_pattern_capture(
            syntax::shared_tokens(self.words.all.clone()),
            self.words.pos as u64,
            |at, name| {
                self.check_binding(&name)?;
                self.declarations.typing.graph.local(at as usize, 0);
                bind(names, name).map(drop)
            },
        );
        match self.pattern_result(result)? {
            Some(name) => Ok(Case::Capture(name, Box::new(pattern))),
            None => Ok(pattern),
        }
    }

    #[cfg(not(rv_scanner))]
    fn pattern_capture(&mut self, pattern: Case, names: &mut BTreeSet<String>) -> Result<Case> {
        if !self.at("as") { return Ok(pattern); }
        self.discard()?;
        let name = self.name()?;
        if Self::reserved_name(&name) {
            return Err(format!("expected a binding name after as, got {name}"));
        }
        self.check_binding(&name)?;
        self.declarations.typing.graph.local(self.words.pos - 1, 0);
        bind(names, name.clone())?;
        if self.at("as") { return Err("a pattern can have only one as binding".into()); }
        Ok(Case::Capture(name, Box::new(pattern)))
    }

    // The RustV parser consumes delimiters and the list rest. Keep the
    // checked children and symbol locations in the current type graph.
    #[cfg(rv_scanner)]
    fn pattern_items(
        &mut self,
        names: &mut BTreeSet<String>,
        depth: usize,
        layout: syntax::rv_PatternLayout,
    ) -> Result<(Vec<Case>, syntax::rv_PatternItems)> {
        use syntax::rv_PatternMember::*;
        let mut cases = Vec::new();
        let result = syntax::rv_pattern_items(
            syntax::shared_tokens(self.words.all.clone()),
            self.words.pos as u64,
            layout,
            |member| {
                match member {
                    v_Item(at) => {
                        self.words.pos = at as usize;
                        let case = self.pattern(names, depth + 1)
                            .map_err(|error| (self.words.pos as u64, error))?;
                        cases.push(case);
                    }
                    v_Rest(at, name) => {
                        self.words.pos = at as usize + 1;
                        self.declarations.typing.graph.local(at as usize, 0);
                        bind(names, name).map_err(|error| (self.words.pos as u64, error))?;
                    }
                }
                Ok(self.words.pos as u64)
            },
        );
        let items = self.pattern_result(result.map(|items| (items.p_next, items)))?;
        Ok((cases, items))
    }

    fn pattern_atom(
        &mut self,
        token: String,
        names: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<Case> {
        use super::syntax::rv_PatternHead::*;
        let pos = self.words.pos - 1;
        let (form, next) = super::syntax::pattern_head(
            self.words.all.clone(),
            pos,
            depth,
            self.declarations.constants.contains_key(&token),
            self.starts_imported_variant(&token),
            self.starts_library_type(&token),
        );
        self.words.pos = next;
        match form {
            v_Any => Ok(Case::Any),
            v_List => self.list_pattern(names, depth),
            #[cfg(rv_scanner)]
            v_Tuple => {
                let (mut cases, items) = self.pattern_items(names, depth, syntax::rv_PatternLayout::v_Group)?;
                if items.p_grouped { Ok(cases.pop().unwrap()) } else { Ok(Case::Tuple(cases)) }
            }
            #[cfg(not(rv_scanner))]
            v_Tuple => self.parenthesized(|p| p.pattern(names, depth + 1), Case::Tuple),
            #[cfg(rv_scanner)]
            v_Constant => match self.declarations.constants.get(&token) {
                Some(Value::v_Flag(flag)) => Ok(Case::Bool(*flag)),
                Some(Value::v_Quoted(text)) => Ok(Case::Text(text.clone())),
                Some(Value::v_Integer(..)) => self.integer_pattern(token),
                _ => Err("floating-point constants cannot be patterns".into()),
            },
            #[cfg(not(rv_scanner))]
            v_Constant => match self.declarations.constants.get(&token) {
                Some(Value::Bool(flag)) => Ok(Case::Bool(*flag)),
                Some(Value::Text(text)) => Ok(Case::Text(text.to_string())),
                Some(Value::Integer(..)) => self.integer_pattern(token),
                _ => Err("floating-point constants cannot be patterns".into()),
            },
            v_Boolean(flag) => Ok(Case::Bool(flag)),
            v_Literal => Ok(Case::Text(token)),
            v_Integer => self.integer_pattern(token),
            v_Imported => Ok(Case::Unit(self.imported_variant(&token)?)),
            v_Local => {
                self.declarations.typing.graph.local(pos, 0);
                bind(names, token)
            }
            v_Named => self.named_pattern(token, names, depth, pos),
            v_Empty => Ok(Case::Unit("Option::None".into())),
            #[cfg(rv_scanner)]
            v_Wrapped(word) => {
                let item = self.pattern(names, depth + 1)?;
                let result = syntax::rv_pattern_wrapper(
                    syntax::shared_tokens(self.words.all.clone()), self.words.pos as u64, word,
                );
                Ok(Case::Positional(self.pattern_result(result)?, vec![item]))
            }
            #[cfg(not(rv_scanner))]
            v_Wrapped(word) => {
                let tag = match word.as_str() {
                    "ok" => "Result::Ok",
                    "err" => "Result::Err",
                    "some" => "Option::Some",
                    _ => return Err(format!("unknown variant pattern {word}")),
                };
                let item = self.pattern(names, depth + 1)?;
                self.end_arguments()?;
                Ok(Case::Positional(tag.into(), vec![item]))
            }
            v_Failure(message) => Err(message),
        }
    }

    fn named_pattern(
        &mut self,
        token: String,
        names: &mut BTreeSet<String>,
        depth: usize,
        pos: usize,
    ) -> Result<Case> {
        use super::syntax::{self, rv_PatternPath::*};
        let mut tag = if self.at(":") { format!("rv_{token}") } else { self.qualified(token)? };
        self.path_separator()?;
        if self.declarations.complete_types {
            let variant = !self.at("{");
            self.declarations.typing.constructor_owner(pos, &tag, variant);
        }
        let (form, next) = syntax::pattern_path(self.words.all.clone(), self.words.pos);
        self.words.pos = next;
        match form {
            v_Failure(message) => return Err(message),
            v_Unit(name) => {
                tag.push_str(&format!("::v_{name}"));
                self.declarations.shape(pos, &tag, Fields::Unit, false);
                return Ok(Case::Unit(tag));
            }
            v_Tuple(name) => {
                tag.push_str(&format!("::v_{name}"));
                #[cfg(rv_scanner)]
                let (fields, _) = self.pattern_items(names, depth, syntax::rv_PatternLayout::v_Variant)?;
                #[cfg(not(rv_scanner))]
                let fields = {
                    let mut fields = Vec::new();
                    while !self.at(")") {
                        fields.push(self.pattern(names, depth + 1)?);
                        if !self.at(",") { break; }
                        self.discard()?;
                    }
                    self.expect(")")?;
                    fields
                };
                self.declarations.shape(pos, &tag, Fields::Positional(fields.len()), false);
                return Ok(Case::Positional(tag, fields));
            }
            v_Record => {}
            v_Fields(name) => tag.push_str(&format!("::v_{name}")),
        }
        let mut fields = BTreeMap::new();
        let mut positions = BTreeMap::new();
        #[cfg(rv_scanner)]
        let rest = {
            let result = syntax::rv_pattern_fields(
                syntax::shared_tokens(self.words.all.clone()),
                self.words.pos as u64,
                |start, name, next, explicit| {
                    let start = start as usize;
                    self.words.pos = next as usize;
                    self.declarations.typing.pattern_field(start, &tag, &name);
                    if positions.insert(name.clone(), start).is_some() {
                        return Ok(None);
                    }
                    let case = self.field_case(start, &name, explicit, names, depth)
                        .map_err(|error| (self.words.pos as u64, error))?;
                    fields.insert(name, case);
                    Ok(Some(self.words.pos as u64))
                },
            );
            self.pattern_result(result)?
        };
        #[cfg(not(rv_scanner))]
        let rest = {
            let mut rest = false;
            while !self.at("}") {
                use syntax::rv_PatternField::*;
                let start = self.words.pos;
                let (form, next) = syntax::pattern_field(self.words.all.clone(), start);
                self.words.pos = next;
                let (name, explicit) = match form {
                    v_Rest => { rest = true; break; }
                    v_Failure(message) => return Err(message),
                    v_Named(name) => (name, true),
                    v_Short(name) => (name, false),
                };
                self.declarations.typing.pattern_field(start, &tag, &name);
                if positions.insert(name.clone(), start).is_some() {
                    self.words.pos = start + 1;
                    return Err(format!("duplicate field {name}"));
                }
                let case = self.field_case(start, &name, explicit, names, depth)?;
                fields.insert(name, case);
                if !self.at(",") { break; }
                self.discard()?;
            }
            self.expect("}")?;
            rest
        };
        self.declarations.shape(pos, &tag, Fields::Named(positions), rest);
        Ok(Case::Named(tag, fields, rest))
    }

    // A short field may name a constant instead of introducing a local.
    fn field_case(
        &mut self,
        start: usize,
        name: &str,
        explicit: bool,
        names: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<Case> {
        if explicit {
            self.pattern(names, depth + 1)
        } else if self.declarations.constants.contains_key(name) {
            self.pattern_from(name.into(), names, depth + 1)
        } else {
            self.declarations.typing.graph.local(start, 0);
            bind(names, name.into())
        }
    }

    // Keep a single set of names for type checking. The parser controls
    // the order of child reads and the precedence of diagnostics.
    fn pattern_alternatives(
        &mut self,
        first: Case,
        names: &BTreeSet<String>,
        binding: bool,
    ) -> Result<Vec<Case>> {
        let mut choices = vec![first];
        if !self.at("|") { return Ok(choices); }
        let mut coverage = Coverage::default();
        if binding { coverage.observe(&choices[0], false)?; }
        #[cfg(rv_scanner)]
        {
            let result = syntax::rv_pattern_alternatives(
                syntax::shared_tokens(self.words.all.clone()),
                self.words.pos as u64,
                binding,
                matches!(choices[0].shape(), Case::Any),
                |at| {
                    self.words.pos = at as usize;
                    let mut bindings = BTreeSet::new();
                    let case = self.pattern(&mut bindings, 0)
                        .map_err(|error| (self.words.pos as u64, error))?;
                    let same = &bindings == names;
                    let choice = syntax::rv_PatternChoice {
                        p_next: self.words.pos as u64,
                        p_same: same,
                        p_wildcard: matches!(case.shape(), Case::Any),
                        p_coverage: if binding && same { coverage.observe(&case, false) } else { Ok(()) },
                    };
                    choices.push(case);
                    Ok(choice)
                },
            );
            self.pattern_result(result.map(|next| (next, ())))?;
        }
        #[cfg(not(rv_scanner))]
        {
            while self.at("|") {
                self.discard()?;
                let mut bindings = BTreeSet::new();
                let case = self.pattern(&mut bindings, 0)?;
                if &bindings != names {
                    let kind = if binding { "binding" } else { "match" };
                    return Err(format!("all {kind} alternatives must bind the same names"));
                }
                if binding { coverage.observe(&case, false)?; }
                choices.push(case);
            }
            if !binding && choices.iter().any(|case| matches!(case.shape(), Case::Any)) {
                return Err("a wildcard must have its own match arm".into());
            }
        }
        Ok(choices)
    }

    #[cfg(rv_scanner)]
    fn binding_test(choices: &[Case], names: &BTreeSet<String>, value: String) -> String {
        syntax::rv_binding_test(
            match_choices(choices),
            syntax::RvList::new(names.iter().cloned().collect()),
            value,
        ).0
    }

    #[cfg(not(rv_scanner))]
    fn binding_test(choices: &[Case], names: &BTreeSet<String>, value: String) -> String {
        if let [only] = choices {
            return only.test(names, value);
        }
        let bindings = lists::tuple(names);
        let mut code = format!("Option::Some({bindings}) = ('rv_choice: {{ let subject = &({value}); ");
        for choice in choices {
            let attempt = choice.extract(names, "subject");
            code.push_str(&format!("if let Option::Some(found) = {attempt} {{ break 'rv_choice Option::Some(found); }} "));
        }
        code.push_str("Option::None })");
        code
    }

    // Scope the annotation to the original subject, before extracting
    // fields or comparing literals. The initializer runs exactly once.
    fn pattern_subject(&mut self, scope: &Scope, minimum: u8) -> Result<(String, Id)> {
        let annotation = if self.at(":") {
            self.discard()?;
            let start = self.words.pos;
            let ty = self.read_type(true)?;
            let id = self.declarations.annotation(&self.words.all[start..self.words.pos]);
            Some((ty, id))
        } else {
            None
        };
        self.expect("=")?;
        let start = self.words.pos;
        let value = self.expression(scope, minimum)?;
        let actual = self.expression_type(scope, start);
        if let Some((ty, expected)) = annotation {
            self.declarations.typing.graph.expect(start, expected, actual);
            let code = format!("({{ let pattern_input: {ty} = {value}; pattern_input }})");
            Ok((code, expected))
        } else {
            Ok((value, actual))
        }
    }

    // A closure must consume every argument. Plain bindings and product
    // patterns can go in the signature. Captures and list views need the
    // same extraction as a let binding, once the closure has been invoked.
    pub(super) fn callback_pattern(
        &mut self,
        scope: &mut Scope,
        index: usize,
        setup: &mut String,
        input: Id,
    ) -> Result<String> {
        let pos = self.words.pos;
        let mut names = BTreeSet::new();
        let case = self.pattern(&mut names, 1)?;
        #[cfg(rv_scanner)]
        let pattern = {
            let (parameter, prefix) = syntax::rv_binding_parameter(
                case.match_tree(), syntax::RvList::new(names.iter().cloned().collect()),
                format!("callback_arg_{index}"), true, false,
            )?;
            setup.push_str(&prefix);
            parameter
        };
        #[cfg(not(rv_scanner))]
        let pattern = {
            if !case.irrefutable() {
                return Err("a callback pattern must always match. Use if let or match inside the callback".into());
            }
            if case.needs_extraction() {
                let slot = format!("callback_arg_{index}");
                let test = case.test(&names, slot.clone());
                setup.push_str(&format!("let {test} else {{ unreachable!() }};\n"));
                slot
            } else {
                case.lower().0
            }
        };
        bind_locals(scope, names)?;
        case.bind_types(self, scope, pos, input);
        self.pattern_locals(pos, self.words.pos, scope);
        Ok(pattern)
    }

    pub(super) fn loop_pattern(
        &mut self,
        scope: &mut Scope,
        filter: bool,
        slot: &str,
        prefix: &mut String,
    ) -> Result<LoopBinding> {
        let position = self.words.pos;
        let mut names = BTreeSet::new();
        // Bare names bind just as they do inside a payload.
        let case = self.pattern(&mut names, 1)?;
        #[cfg(rv_scanner)]
        let binding = {
            let (parameter, setup) = syntax::rv_binding_parameter(
                case.match_tree(), syntax::RvList::new(names.iter().cloned().collect()),
                slot.into(), false, filter,
            )?;
            prefix.push_str(&setup);
            parameter
        };
        #[cfg(not(rv_scanner))]
        let binding = {
            if case.irrefutable() && !case.needs_extraction() {
                case.lower().0
            } else if filter || case.irrefutable() {
                // Reuse the same pattern tests as let-else, including nested
                // strings. Skip the current item before entering the user's body.
                let test = case.test(&names, slot.into());
                prefix.push_str(&format!("let {test} else {{ continue; }};\n"));
                slot.into()
            } else {
                return Err("a for pattern must always match. Use for let to skip unmatched items".into());
            }
        };
        bind_locals(scope, names)?;
        Ok(LoopBinding { position, end: self.words.pos, case, code: binding })
    }

    // Keep the checked children in the active graph. A successful
    // binding is visible only while reading the rest of the chain.
    fn condition_term(
        &mut self,
        scope: &Scope,
        success: &mut Option<Scope>,
        binding: bool,
        extend: bool,
        minimum: u8,
    ) -> Result<(String, BTreeSet<String>, bool)> {
        let first = self.words.pos;
        let current = success.as_ref().unwrap_or(scope);
        let mut names = BTreeSet::new();
        if !binding {
            let mut guard = self.expression(current, minimum)?;
            let extended = extend && self.at("||");
            if extended {
                guard = self.finish_expression(current, first, 0, guard)?;
            }
            let expected = self.declarations.typing.graph.atom("bool");
            self.expect_expression(current, first, expected);
            return Ok((guard, names, extended));
        }
        self.discard()?;
        let case = self.pattern(&mut names, 0)?;
        let choices = self.pattern_alternatives(case, &names, true)?;
        let end = self.words.pos;
        let whole = choices.len() == 1 && matches!(choices[0].shape(), Case::Any | Case::Bool(_));
        let (value, input) = self.pattern_subject(current, if whole { 0 } else { minimum })?;
        let test = format!("let {}", Self::binding_test(&choices, &names, value));
        let inner = success.get_or_insert_with(|| scope.clone());
        for name in &names {
            inner.bindings.define(name.clone(), Binding::v_Immutable, 0);
        }
        for case in &choices { case.bind_types(self, inner, first, input); }
        self.pattern_locals(first, end, inner);
        Ok((test, names, false))
    }

    #[cfg(rv_scanner)]
    pub(super) fn condition(&mut self, scope: &Scope) -> Result<(String, Option<Scope>)> {
        let mut success = None;
        let result = syntax::rv_binding_condition(
            syntax::shared_tokens(self.words.all.clone()),
            self.words.pos as u64,
            |pos, binding, extend, minimum| {
                self.words.pos = pos as usize;
                let (code, names, extended) = self
                    .condition_term(scope, &mut success, binding, extend, minimum as u8)
                    .map_err(|reason| (self.words.pos as u64, reason))?;
                Ok(syntax::rv_ConditionTerm {
                    p_next: self.words.pos as u64,
                    p_code: code,
                    p_names: syntax::RvList::new(names.into_iter().collect()),
                    p_extended: extended,
                })
            },
        );
        Ok((self.pattern_result(result)?, success))
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn condition(&mut self, scope: &Scope) -> Result<(String, Option<Scope>)> {
        let and = super::precedence("&&");
        let mut tests = Vec::new();
        let mut success = None;
        let mut bound = BTreeSet::new();
        loop {
            let binding = self.at("let");
            let (test, names, extended) = self.condition_term(
                scope, &mut success, binding, tests.is_empty() && !binding, and + u8::from(binding),
            )?;
            for name in names {
                if !bound.insert(name.clone()) { return Err(format!("duplicate binding {name}")); }
            }
            tests.push(test);
            if self.at("||") || extended && self.at("&&") {
                return Err("put || in parentheses when combining it with let".into());
            }
            if !self.at("&&") { break; }
            self.discard()?;
        }
        if tests.len() == 1 {
            return Ok((tests.pop().unwrap(), success));
        }
        // The SDK also targets Rust 2021. Nest tests and move all the
        // successful bindings out together. The body and the failure path
        // each appear once and return, ?, break and continue keep their scope.
        let tuple = bound.iter().map(|name| format!("p_{name},")).collect::<String>();
        let mut code = format!("let Option::Some(({tuple})) = (");
        for test in &tests {
            code.push_str(&format!("if {test} {{ "));
        }
        code.push_str(&format!("Option::Some(({tuple}))"));
        code.push_str(&" } else { Option::None }".repeat(tests.len()));
        code.push(')');
        Ok((code, success))
    }

    pub(super) fn let_pattern(
        &mut self,
        local: String,
        writable: bool,
        scope: &mut Scope,
        code: &mut String,
    ) -> Result<()> {
        let mut names = BTreeSet::new();
        let pos = self.words.pos - 1;
        let case = self.pattern_from(local, &mut names, 0)?;
        let choices = self.pattern_alternatives(case, &names, true)?;
        let end = self.words.pos;
        let (value, input) = self.pattern_subject(scope, 0)?;
        #[cfg(rv_scanner)]
        let (needs_else, rebind) = {
            let binding = syntax::rv_binding_local(
                match_choices(&choices), syntax::RvList::new(names.iter().cloned().collect()),
                value, writable, self.at("else"),
            )?;
            code.push_str(&binding.p_prefix);
            (binding.p_fallback, binding.p_rebind)
        };
        #[cfg(not(rv_scanner))]
        let needs_else = {
            let needs_else = choices.len() > 1 || !choices[0].irrefutable() || self.at("else");
            if writable && needs_else { return Err("let-else bindings are immutable".into()); }
            code.push_str("let ");
            code.push_str(&Self::binding_test(&choices, &names, value));
            needs_else
        };
        if needs_else {
            self.expect("else")?;
            code.push_str(" else ");
            // Both the initializer and the failure block see the old scope.
            self.flow.push(FlowOp::v_Fallback);
            self.block_with_prefix(scope.clone(), code, "", 0)?;
            self.flow.fallback(self.words.pos - 1);
        }
        #[cfg(not(rv_scanner))]
        if !needs_else && choices[0].needs_extraction() {
            code.push_str(" else { unreachable!() }");
        }
        self.expect(";")?;
        code.push_str(";\n");
        for case in &choices { case.bind_types(self, scope, pos, input); }
        self.pattern_locals(pos, end, scope);
        if writable {
            for name in names {
                if scope.bindings.bind(name.clone(), Binding::v_Mutable).is_some() {
                    return Err(format!("duplicate binding {name}"));
                }
                #[cfg(not(rv_scanner))]
                code.push_str(&format!("let mut p_{name} = p_{name};\n"));
            }
            #[cfg(rv_scanner)]
            code.push_str(&rebind);
            Ok(())
        } else {
            bind_locals(scope, names)
        }
    }

    pub(super) fn match_body(&mut self, scope: &Scope) -> Result<String> {
        let pos = self.words.pos - 1;
        let mut value = self.expression(scope, 0)?;
        let input = self.expression_type(scope, pos + 1);
        let end = self.words.pos;
        self.expect("{")?;
        let output = self.declarations.typing.graph.branch(pos);
        self.flow.push(FlowOp::v_Choice);
        let mut arms: Vec<Arm> = Vec::new();
        let mut coverage = Coverage::default();
        while !self.at("}") {
            let first = self.words.pos;
            let mut names = BTreeSet::new();
            let case = self.pattern(&mut names, 0)?;
            let choices = self.pattern_alternatives(case, &names, false)?;
            let guarded = self.at("if");
            let mut distinct = BTreeSet::new();
            for case in &choices {
                if guarded && !distinct.insert(case) {
                    return Err(UNREACHABLE.into());
                }
                coverage.observe(case, guarded)?;
            }
            let mut inner = with_names(scope, &names);
            for case in &choices { case.bind_types(self, &mut inner, first, input); }
            self.pattern_locals(first, self.words.pos, &inner);
            let guard = if guarded {
                self.discard()?;
                let start = self.words.pos;
                self.flow.push(FlowOp::v_Guard);
                let guard = self.expression(&inner, 0)?;
                self.flow.close();
                let expected = self.declarations.typing.graph.atom("bool");
                self.expect_expression(&inner, start, expected);
                Some(guard)
            } else {
                None
            };
            let mut body = String::new();
            // Guards borrow their inputs. Only the selected arm owns them.
            for name in &names {
                inner.bindings.mark_local(name, self.words.pos + 1);
            }
            let hit = self.arm_probe(pos, "match", arms.len());
            self.block_with_prefix(inner, &mut body, &hit, output)?;
            arms.push(Arm {
                choices,
                names,
                guard,
                body,
            });
        }
        self.expect("}")?;
        self.flow.close();
        if arms.iter().all(|arm| arm.guard.is_some()) {
            return Err("match needs an unconditional arm".into());
        }
        self.declarations.typing.graph.remember(pos, self.words.pos, output);
        coverage.check(&mut self.declarations, pos)?;
        #[cfg(rv_scanner)]
        let projected = coverage.projected;
        #[cfg(not(rv_scanner))]
        let projected = arms.iter().any(|arm| arm.choices.iter().any(Case::needs_extraction));
        if !coverage.complete {
            let fallback = if projected { coverage.check_projected().err() } else { None };
            matrix::queue(&mut self.declarations, pos, &arms, fallback)?;
        }
        if !projected && coverage.family.as_deref() == Some("text") {
            // A guard can change the subject before a later arm sees it.
            // Literal tests without captures finish before any body runs.
            let borrowed = if arms.iter().all(|arm| arm.guard.is_none() && arm.names.is_empty()) {
                let reads = super::reads::Reads { scope, graph: &self.declarations.typing.graph };
                reads.text_piece(&self.words.all[pos + 1..end])
            } else { None };
            value = borrowed.unwrap_or_else(|| format!("String::as_str(&({value}))"));
        }
        Ok(lower_match(value, arms, projected))
    }
}
