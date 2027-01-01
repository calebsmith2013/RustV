// SPDX-License-Identifier: GPL-3.0-only
//! Decompose a RustV list through its borrowed slice. Only published bindings
//! become owned RustV values. A skipped middle never needs a new buffer.
use super::{Arm, Coverage, UNREACHABLE};
use super::{Case, Parser, Result};
use super::bind;
use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct List {
    pub(super) before: Vec<Case>,
    // None is an exact match. "_" ignores any number of middle elements.
    pub(super) rest: Option<String>,
    pub(super) after: Vec<Case>,
}

impl Parser {
    pub(super) fn list_pattern(
        &mut self,
        names: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<Case> {
        let mut list = List {
            before: Vec::new(),
            rest: None,
            after: Vec::new(),
        };
        while !self.at("]") {
            if self.at("..") {
                self.discard()?;
                if list.rest.is_some() {
                    return Err("a list pattern can have only one ..".into());
                }
                let name = if self.at(",") || self.at("]") {
                    "_".into()
                } else {
                    self.name()?
                };
                if name != "_" { self.declarations.typing.graph.local(self.words.pos - 1, 0); }
                bind(names, name.clone())?;
                list.rest = Some(name);
            } else {
                let item = self.pattern(names, depth + 1)?;
                if list.rest.is_some() {
                    list.after.push(item);
                } else {
                    list.before.push(item);
                }
            }
            if !self.at(",") {
                break;
            }
            self.discard()?;
        }
        self.expect("]")?;
        Ok(Case::List(list))
    }
}

impl List {
    pub(super) fn any_length(&self) -> bool {
        self.rest.is_some() && self.min_len() == 0
    }

    pub(super) fn lengths(&self) -> Option<(i128, i128)> {
        if !self.before.iter().chain(&self.after).all(Case::irrefutable) { return None; }
        let lo = self.min_len() as i128;
        Some((lo, if self.rest.is_some() { u64::MAX as i128 } else { lo }))
    }

    fn min_len(&self) -> usize {
        self.before.len() + self.after.len()
    }

    pub(super) fn covers(&self, other: &Self) -> bool {
        if self.rest.is_none() {
            return other.rest.is_none()
                && self.min_len() == other.min_len()
                && self
                    .before
                    .iter()
                    .zip(&other.before)
                    .all(|(a, b)| a.covers(b));
        }
        if self.min_len() > other.min_len() {
            return false;
        }
        // For an exact pattern the suffix lines up with the last fixed items.
        let end = if other.rest.is_some() {
            &other.after
        } else {
            &other.before
        };
        self.before
            .iter()
            .enumerate()
            .all(|(i, a)| a.covers(other.before.get(i).unwrap_or(&Case::Any)))
            && self.after.iter().rev().enumerate().all(|(i, a)| {
                let item = end
                    .len()
                    .checked_sub(i + 1)
                    .map(|j| &end[j])
                    .unwrap_or(&Case::Any);
                a.covers(item)
            })
    }
}

impl super::VariantCoverage {
    fn covers_payload(&self) -> bool {
        self.patterns.iter().any(|case| match case {
            Case::Unit(_) => true,
            Case::Named(_, fields, _) => fields.values().all(Case::irrefutable),
            Case::Positional(_, fields) => fields.iter().all(Case::irrefutable),
            _ => false,
        })
    }
}

impl Coverage {
    // The backend cannot see through projected slices. A single payload
    // already has recursive coverage checks, including list lengths. For
    // correlated fields retain this fallback if the matrix check is inconclusive.
    pub(super) fn check_projected(&self) -> Result<()> {
        if self.complete {
            return Ok(());
        }
        for branch in self.branches.iter().flatten() {
            branch.check_projected()?;
        }
        if let Some((_, coverage)) = &self.tuple {
            if let Some(payload) = &coverage.payload {
                payload.check_projected()?;
            } else {
                return Err("match needs a fallback for the remaining fields. Add a final _ arm".into());
            }
        }
        for (tag, coverage) in &self.named {
            if let Some(payload) = &coverage.payload {
                payload.check_projected()?;
            } else if !coverage.is_empty()
                && (!tag.starts_with("rv_")
                    || !coverage.covers_payload())
            {
                return Err("match needs a fallback for the remaining fields. Add a final _ arm".into());
            }
        }
        Ok(())
    }

    pub(super) fn observe_list(&mut self, pattern: &List, guarded: bool) -> Result<()> {
        let start = pattern.min_len() as i128;
        let end = if pattern.rest.is_some() {
            i128::from(u64::MAX)
        } else {
            start
        };
        let any_items = pattern
            .before
            .iter()
            .chain(&pattern.after)
            .all(Case::irrefutable);
        // A pattern such as [1, ..] can be unreachable, but cannot by
        // itself cover every nonempty list.
        self.range(super::Width::WORD, start, end, guarded || !any_items)?;
        if self.lists.iter().any(|previous| previous.covers(pattern)) {
            return Err(UNREACHABLE.into());
        }
        if !guarded && !any_items {
            self.lists.push(pattern.clone());
        }
        Ok(())
    }
}

pub(super) fn tuple(names: &BTreeSet<String>) -> String {
    let fields: String = names.iter().map(|name| format!("p_{name},")).collect();
    format!("({fields})")
}

impl Case {
    pub(super) fn needs_extraction(&self) -> bool {
        match self {
            Self::List(_) | Self::Capture(..) => true,
            Self::Positional(_, items) | Self::Tuple(items) => items.iter().any(Self::needs_extraction),
            Self::Named(_, fields, _) => fields.values().any(Self::needs_extraction),
            _ => false,
        }
    }

    // Match lists against slices and borrow aliased records or variants so
    // the whole and individual fields can coexist. Materialize the tuple
    // only after every length, literal and variant check has succeeded.
    pub(super) fn extract(&self, names: &BTreeSet<String>, subject: &str) -> String {
        let mut todo = Vec::new();
        let mut rest = BTreeSet::new();
        let mut code = String::from("'rv_pattern: { ");
        let mut capture = |part| {
            let name = format!("part_{}", todo.len());
            todo.push(part);
            name
        };
        let shape = self.render(&mut capture);
        // The outer shape can be irrefutable even when a nested list
        // rejects the value. Limit this lint allowance to generated tests.
        code.push_str(&format!(
            "#[allow(irrefutable_let_patterns)] let {shape} = {subject} else {{ break 'rv_pattern Option::None; }}; "
        ));
        let mut index = 0;
        while index < todo.len() {
            let part = todo[index];
            let name = format!("part_{index}");
            index += 1;
            match part {
                Self::Text(text) => code.push_str(&format!(
                    "if String::as_str({name}) != {text} {{ break 'rv_pattern Option::None; }}; "
                )),
                Self::List(list) => {
                    let mut capture = |part| {
                        let name = format!("part_{}", todo.len());
                        todo.push(part);
                        name
                    };
                    let mut items: Vec<_> = list
                        .before
                        .iter()
                        .map(|item| item.render(&mut capture))
                        .collect();
                    if let Some(middle) = &list.rest {
                        if middle == "_" {
                            items.push("..".into());
                        } else {
                            rest.insert(middle);
                            items.push(format!("p_{middle} @ .."));
                        }
                    }
                    items.extend(list.after.iter().map(|item| item.render(&mut capture)));
                    let pattern = items.join(",");
                    code.push_str(&format!(
                        "#[allow(irrefutable_let_patterns)] let [{pattern}] = RvList::as_slice({name}) else {{ break 'rv_pattern Option::None; }}; "
                    ));
                }
                _ => unreachable!(),
            }
        }
        code.push_str("Option::Some((");
        for name in names {
            if rest.contains(name) {
                code.push_str(&format!("RvList::from_vec(p_{name}.to_vec()),"));
            } else {
                code.push_str(&format!("Clone::clone(p_{name}),"));
            }
        }
        code.push_str(")) }");
        code
    }
}

// An alternative with a false guard must retry the next pattern. Matching
// one field at a time also keeps the user's guard and body single-copy.
pub(super) fn lower_match(value: String, arms: Vec<Arm>) -> String {
    let mut code = format!("{{ let pattern_subject = &({value}); ");
    for arm in arms {
        let bindings = tuple(&arm.names);
        let mut choices = arm
            .choices
            .iter()
            .map(|case| case.extract(&arm.names, "pattern_subject"));
        let mut test = choices.next().unwrap();
        if arm.choices.len() > 1 {
            let mut fields = String::from("a0: T,");
            let mut items = format!("a0: {test},");
            let mut patterns = vec![format!(
                "Alternatives {{ a0: Option::Some({bindings}), .. }}"
            )];
            for (i, next) in choices.enumerate() {
                let name = format!("a{}", i + 1);
                fields.push_str(&format!("{name}: T,"));
                items.push_str(&format!("{name}: {next},"));
                patterns.push(format!(
                    "Alternatives {{ {name}: Option::Some({bindings}), .. }}"
                ));
            }
            let pattern = patterns.join(" | ");
            let guard = arm
                .guard
                .map(|expr| format!(" if {expr}"))
                .unwrap_or_default();
            test = format!(
                "{{ struct Alternatives<T> {{ {fields} }} match (Alternatives {{ {items} }}) {{
                {pattern}{guard} => Option::Some({bindings}), _ => Option::None }} }}"
            );
        } else if let Some(guard) = arm.guard {
            test = format!("match ({test}) {{ Option::Some({bindings}) if {guard} => Option::Some({bindings}), _ => Option::None }}");
        }
        code.push_str(&format!(
            "if let Option::Some({bindings}) = ({test}) {} else ",
            arm.body
        ));
    }
    code.push_str("{ unreachable!() } }");
    code
}
