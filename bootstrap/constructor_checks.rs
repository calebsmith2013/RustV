// SPDX-License-Identifier: GPL-3.0-only
//! Lend collected declarations to the synchronous RustV diagnostics.
//! Keep the seed's BTree traversal order without copying entire scopes.
use super::super::{scanner::*, spelling, Result};
use super::{Checks, Declaration, Declarations, Fields, Usage, CONTAINERS, SIMPLE_TYPES};
use std::collections::{BTreeMap, BTreeSet};

fn check(issue: String) -> Result<()> {
    if issue.is_empty() {
        Ok(())
    } else {
        Err(issue)
    }
}

pub(in super::super) fn arguments(count: usize) -> String {
    rv_argument_label(count as u64)
}

fn payload<T>(fields: &Fields<T>) -> rv_Payload {
    match fields {
        Fields::Unit => rv_Payload::v_Unit,
        Fields::Positional(n) => rv_Payload::v_Positional(*n as u64),
        Fields::Named(_) => rv_Payload::v_Named,
    }
}

fn named(
    label: &str,
    expected: &BTreeSet<String>,
    actual: &BTreeMap<String, usize>,
    rest: bool,
    at: &mut usize,
) -> Result<()> {
    let mut supplied = actual.iter();
    let mut required = expected.iter();
    let issue = rv_check_fields(
        actual.len() as u64,
        expected.len() as u64,
        rest,
        |_| {
            let (name, &site) = supplied.next().unwrap();
            (!expected.contains(name)).then_some(site as u64)
        },
        |_| !actual.contains_key(required.next().unwrap()),
    );
    match issue {
        rv_FieldIssue::v_Valid => Ok(()),
        rv_FieldIssue::v_Extra(i, site) => {
            *at = site as usize;
            let name = actual.keys().nth(i as usize).unwrap();
            let choices = expected.iter().filter(|key| !actual.contains_key(*key));
            let hint = spelling::closest(name, choices.map(String::as_str));
            Err(rv_field_issue(
                label.to_owned(),
                name.clone(),
                false,
                hint.map(str::to_owned),
            ))
        }
        rv_FieldIssue::v_Missing(i) => {
            let name = expected.iter().nth(i as usize).unwrap();
            Err(rv_field_issue(label.to_owned(), name.clone(), true, None))
        }
    }
}

fn exhaustive(
    name: &str,
    variants: &BTreeMap<String, Fields>,
    covered: &BTreeSet<String>,
) -> Result<()> {
    let mut keys = variants.keys();
    check(rv_uncovered_variant(
        name.to_owned(),
        variants.len() as u64,
        |_| {
            let variant = keys.next().unwrap();
            (!covered.contains(variant)).then(|| variant.clone())
        },
    ))
}

impl Declarations {
    // Borrow the indexes until the file's error budget is exhausted.
    pub(in super::super) fn validate(
        &self,
        checks: Checks,
        native_core: Option<&std::collections::HashSet<String>>,
        profile: Option<super::super::capabilities::Target>,
        mut report: impl FnMut(usize, String) -> bool,
    ) {
        let mut entries = checks.0.into_iter();
        rv_validate_uses(entries.len() as u64, |_| {
            let (mut site, usage) = entries.next().unwrap();
            let independent = matches!(usage, Usage::TypeName(..));
            if let Usage::Value { target, fields: Fields::Positional(_), .. }
                | Usage::Callback(target, _) = &usage
            {
                if profile.is_some() || native_core.is_some() {
                    let issue = rv_call_restriction(
                        target.clone(), self.functions.contains_key(target),
                        || profile.and_then(|p| p.check("call", target)),
                        || native_core.is_some_and(|names| names.contains(target)),
                    );
                    if !issue.is_empty() { return (site as u64, false, issue); }
                }
            }
            let error = self.check(usage, &mut site).err().unwrap_or_default();
            (site as u64, independent, error)
        }, |site, message| report(site as usize, message))
    }

    // Lend the matching layout to RustV. Only a named payload needs
    // a second lookup, for the original field offsets and spellings.
    fn check(&self, usage: Usage, site: &mut usize) -> Result<()> {
        match usage {
            Usage::TypeName(name, actual) => {
                let declared = self.types.contains_key(&name)
                    .then(|| self.type_arities.get(&name).copied().unwrap_or(0) as u64);
                check(rv_type_use_issue(name.clone(), actual as u64, declared,
                    CONTAINERS.contains(&name.as_str()), self.complete_types, || {
                        let visible = self.types.keys().map(String::as_str)
                            .filter(|s| !s.starts_with("__rv_local_"));
                        let choices = SIMPLE_TYPES.iter().chain(CONTAINERS).copied().chain(visible);
                        spelling::unknown("type", &name, choices)
                    }))
            }
            Usage::TypeArguments(name, actual) => {
                let declared = (self.functions.contains_key(&name) || self.types.contains_key(&name))
                    .then(|| self.arities.get(&name).copied().unwrap_or(0) as u64);
                check(rv_explicit_use_issue(name.clone(), actual as u64, declared, || {
                    super::super::semantic_types::explicit_parameters(&format!("rv_{name}"))
                        .map_or(0, |(_, _, count)| count as u64)
                }))
            }
            Usage::Value { target, fields, rest } => {
                use rv_ValueOwner as Owner;
                let selected = rv_value_reference(target, payload(&fields), |name, member| {
                    match self.types.get(&name) {
                        None => Owner::v_Missing,
                        Some(Declaration::Alias(_)) => Owner::v_Alias,
                        Some(Declaration::Record(_)) => Owner::v_Record,
                        Some(Declaration::Enum(items)) => Owner::v_Enum(items.get(&member).map(payload)),
                    }
                }, |name| self.functions.get(&name).map(|n| *n as u64))?;
                if let Some((name, member)) = selected {
                    let Fields::Named(actual) = fields else { unreachable!() };
                    match &self.types[&name] {
                        Declaration::Record(expected) => named(&name, expected, &actual, rest, site),
                        Declaration::Enum(items) => {
                            let Fields::Named(expected) = &items[&member] else { unreachable!() };
                            named(&format!("{name}::{member}"), expected, &actual, rest, site)
                        }
                        _ => unreachable!(),
                    }
                } else {
                    Ok(())
                }
            }
            Usage::Callback(name, expected) => match self.functions.get(&name) {
                Some(actual) => check(rv_argument_issue(expected as u64, *actual as u64, true, || name.clone())),
                None => Ok(()),
            },
            Usage::Product(cases) => cases.check(self),
            Usage::Match(name, covered) => match self.types.get(&name) {
                Some(Declaration::Enum(variants)) => exhaustive(&name, variants, &covered),
                _ => Ok(()),
            },
        }
    }
}
