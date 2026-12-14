// SPDX-License-Identifier: GPL-3.0-only
//! Check references to RustV declarations after parsing all source files.
//! Keep checks for imported types and built-ins in their respective backends.
use super::signatures::CallbackSlot;
use super::Result;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[path = "type_aliases.rs"]
mod type_aliases;

pub(super) enum Fields<F = BTreeSet<String>> {
    Unit,
    Positional(usize),
    Named(F),
}

// Unlike a declaration, a use must remember where each field was written.
type Supplied = Fields<BTreeMap<String, usize>>;

enum Declaration {
    Alias(BTreeSet<String>),
    Record(BTreeSet<String>),
    Enum(BTreeMap<String, Fields>),
}

enum Usage {
    TypeArguments(String, usize),
    Value {
        target: String,
        fields: Supplied,
        rest: bool,
    },
    Callback(String, usize),
    Match(String, BTreeSet<String>),
}

#[derive(Default)]
pub(super) struct Declarations {
    pub(super) constants: super::constants::Values,
    aliases: type_aliases::Aliases,
    types: HashMap<String, Declaration>,
    functions: HashMap<String, usize>,
    arities: HashMap<String, usize>,
    // Include functions without callbacks. A user function can shadow a
    // runtime helper and recurse even when its definition follows the call.
    signatures: HashMap<String, Vec<CallbackSlot>>,
    // Field declaration order matters for positional calls. The normal
    // record parser still checks every type, name and duplicate.
    constructors: BTreeMap<String, Vec<String>>,
    pending: Vec<(usize, Usage)>,
}

// Offsets are local to the source that contains the reference, even when
// the corresponding declaration is in a different file.
pub(super) struct Checks(Vec<(usize, Usage)>);

impl Declarations {
    pub(super) fn has_main(&self) -> bool {
        // Record constructors share the function namespace. An enum of
        // the same name lives only in the type namespace.
        self.functions.contains_key("main")
            && !matches!(self.types.get("main"), Some(Declaration::Record(_)))
    }

    // A caller may precede the function or live in another source file. Scan
    // for the position, arity and capture permissions of each callback.
    // The regular parser checks types and reports malformed signatures.
    pub(super) fn discover_calls(&mut self, words: &[String]) {
        super::signatures::discover(words, |name, shape| {
            debug_assert!(shape.slots.iter().all(|slot| slot.position < shape.count));
            self.signatures.insert(name, shape.slots);
        });
        for statement in words.split_inclusive(|token| token == ";") {
            self.aliases.discover(statement);
            // The preceding function can end in a tail expression. A field
            // or parameter named `struct` there is not a record header.
            let Some(index) = statement.windows(3).position(|header| {
                header[0] == "struct" && super::modules::ident(&header[1])
                    && matches!(header[2].as_str(), "(" | "<")
            }) else { continue };
            let record = &statement[index..];
            let name = &record[1];
            let fields = super::signatures::record_names(record);
            self.constructors.entry(format!("rv_{name}")).or_insert(fields);
        }
    }

    pub(super) fn constructor_fields(&self, target: &str) -> Option<&[String]> {
        self.constructors.get(target).map(Vec::as_slice)
    }

    pub(super) fn optional_field(&self, words: &[String], parameters: &[String]) -> bool {
        self.aliases.optional(words, parameters)
    }

    pub(super) fn is_function(&self, target: &str) -> bool {
        self.signatures.contains_key(target)
    }

    pub(super) fn callback_slot(&self, target: &str, position: usize) -> Option<CallbackSlot> {
        self.signatures.get(target)?.iter().find(|slot| slot.position == position).copied()
    }

    fn declare(&mut self, name: &str, decl: Declaration) -> Result<()> {
        if self.types.insert(name.to_owned(), decl).is_some() {
            return Err(format!("duplicate type {name}"));
        }
        Ok(())
    }

    pub(super) fn type_alias(&mut self, name: &str, dependencies: BTreeSet<String>) -> Result<()> {
        // Each cycle closes when its last declaration is parsed, even across
        // files. Follow only other aliases. A record is a real type boundary.
        let mut pending: Vec<_> = dependencies.iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(item) = pending.pop() {
            if item == name { return Err(format!("recursive type alias {name}")); }
            if seen.insert(item) {
                if let Some(Declaration::Alias(next)) = self.types.get(item) {
                    pending.extend(next);
                }
            }
        }
        self.declare(name, Declaration::Alias(dependencies))
    }

    pub(super) fn record(&mut self, name: &str, fields: BTreeSet<String>) -> Result<()> {
        self.function(name, fields.len())?;
        self.declare(name, Declaration::Record(fields))
    }

    pub(super) fn enumeration(
        &mut self,
        name: &str,
        variants: BTreeMap<String, Fields>,
    ) -> Result<()> {
        self.declare(name, Declaration::Enum(variants))
    }

    pub(super) fn function(&mut self, name: &str, count: usize) -> Result<()> {
        if self.constants.contains_key(name) {
            return Err(format!("function or constructor {name} conflicts with a constant"));
        }
        if self.functions.insert(name.to_owned(), count).is_some() {
            return Err(format!("duplicate function or constructor {name}"));
        }
        Ok(())
    }

    pub(super) fn type_parameters(&mut self, name: &str, count: usize) {
        if count != 0 { self.arities.insert(name.to_owned(), count); }
    }

    pub(super) fn type_arguments(&mut self, pos: usize, name: &str, count: usize) {
        self.pending.push((pos, Usage::TypeArguments(name.to_owned(), count)));
    }

    pub(super) fn value(&mut self, pos: usize, target: &str, fields: Supplied, rest: bool) {
        if let Some(target) = target.strip_prefix("rv_") {
            self.pending.push((
                pos,
                Usage::Value {
                    target: target.to_owned(),
                    fields,
                    rest,
                },
            ));
        }
    }

    pub(super) fn callback(&mut self, pos: usize, target: &str, expected: usize) {
        if let Some(name) = target.strip_prefix("rv_") {
            self.pending
                .push((pos, Usage::Callback(name.to_owned(), expected)));
        }
    }

    pub(super) fn exhaustive(&mut self, pos: usize, name: &str, covered: BTreeSet<String>) {
        self.pending
            .push((pos, Usage::Match(name.to_owned(), covered)));
    }

    pub(super) fn finish_file(&mut self, offsets: &[usize]) -> Checks {
        let mut checks = std::mem::take(&mut self.pending);
        for (pos, usage) in &mut checks {
            *pos = offsets[*pos];
            if let Usage::Value { fields: Fields::Named(fields), .. } = usage {
                for field in fields.values_mut() {
                    *field = offsets[*field];
                }
            }
        }
        Checks(checks)
    }

    pub(super) fn validate(
        &self,
        checks: Checks,
        native_core: Option<&std::collections::HashSet<String>>,
    ) -> std::result::Result<(), (usize, String)> {
        for (mut offset, usage) in checks.0 {
            // A local definition, including one later in the file, can
            // share a name with a native-only prelude function.
            if let Some(native) = native_core {
                if let Usage::Value { target, fields: Fields::Positional(_), .. }
                    | Usage::Callback(target, _) = &usage
                {
                    if !self.functions.contains_key(target) && native.contains(target) {
                        let reason = if target == "sleep" {
                            "sleep requires the native scheduler".to_owned()
                        } else {
                            format!("{target} is unavailable in the playground")
                        };
                        return Err((offset, reason));
                    }
                }
            }
            self.check(usage, &mut offset).map_err(|error| (offset, error))?;
        }
        Ok(())
    }

    fn check(&self, usage: Usage, at: &mut usize) -> Result<()> {
        match usage {
            Usage::TypeArguments(name, actual) => {
                let expected = self.arities.get(&name).copied().unwrap_or(0);
                if expected != actual {
                    let suffix = if expected == 1 { "" } else { "s" };
                    return Err(format!("{name} expects {expected} type argument{suffix}, got {actual}"));
                }
            }
            Usage::Value {
                target,
                fields,
                rest,
            } => {
                let owner = target.split_once("::v_").map_or(target.as_str(), |(name, _)| name);
                if matches!(self.types.get(owner), Some(Declaration::Alias(_))) && !self.functions.contains_key(owner) {
                    return Err(format!("{owner} is a type alias. Use the original constructor"));
                }
                if let Some((name, variant)) = target.split_once("::v_") {
                    match self.types.get(name) {
                        Some(Declaration::Enum(variants)) => {
                            let label = format!("{name}::{variant}");
                            let shape = variants
                                .get(variant)
                                .ok_or_else(|| format!("unknown variant {label}"))?;
                            shape.check(&label, fields, rest, at)?;
                        }
                        Some(Declaration::Record(_)) => {
                            return Err(format!("{name} is a record and has no variants"))
                        }
                        Some(Declaration::Alias(_)) | None => {}
                    }
                } else if let Fields::Positional(actual) = fields {
                    if let Some(&expected) = self.functions.get(&target) {
                        count(&target, expected, actual)?;
                    }
                } else if let Fields::Named(actual) = fields {
                    match self.types.get(&target) {
                        Some(Declaration::Record(expected)) => {
                            named(&target, expected, &actual, rest, at)?
                        }
                        Some(Declaration::Enum(_)) => {
                            return Err(format!("expected a variant of {target}"))
                        }
                        Some(Declaration::Alias(_)) | None => {}
                    }
                }
            }
            Usage::Callback(name, expected) => {
                if let Some(&actual) = self.functions.get(&name) {
                    if actual != expected {
                        return Err(format!(
                            "callback {name} must take {}, got {actual}",
                            arguments(expected)
                        ));
                    }
                }
            }
            Usage::Match(name, covered) => {
                if let Some(Declaration::Enum(variants)) = self.types.get(&name) {
                    if let Some(missing) = variants.keys().find(|v| !covered.contains(*v)) {
                        return Err(format!("match needs an unconditional arm for {name}::{missing} or a final _ arm"));
                    }
                }
            }
        }
        Ok(())
    }
}

impl Fields {
    fn check(&self, label: &str, supplied: Supplied, rest: bool, at: &mut usize) -> Result<()> {
        match (self, supplied) {
            (Self::Unit, Fields::Unit) => Ok(()),
            (Self::Positional(expected), Fields::Positional(actual)) => {
                count(label, *expected, actual)
            }
            (Self::Named(expected), Fields::Named(actual)) => named(label, expected, &actual, rest, at),
            (Self::Unit, _) => Err(format!("{label} has no payload")),
            (Self::Positional(n), _) => {
                Err(format!("{label} expects {} in parentheses", arguments(*n)))
            }
            (Self::Named(_), _) => Err(format!("{label} expects named fields")),
        }
    }
}

pub(super) fn arguments(n: usize) -> String {
    format!("{n} argument{}", if n == 1 { "" } else { "s" })
}

fn count(label: &str, expected: usize, actual: usize) -> Result<()> {
    if actual != expected {
        return Err(format!(
            "{label} expects {}, got {actual}",
            arguments(expected)
        ));
    }
    Ok(())
}

fn named(
    label: &str,
    expected: &BTreeSet<String>,
    actual: &BTreeMap<String, usize>,
    rest: bool,
    at: &mut usize,
) -> Result<()> {
    if let Some((extra, offset)) = actual.iter()
        .filter(|(name, _)| !expected.contains(*name))
        .min_by_key(|(_, pos)| *pos)
    {
        *at = *offset;
        let mut message = format!("unknown field {extra} in {label}");
        let choices = expected.iter().filter(|name| !actual.contains_key(*name));
        if let Some(name) = super::spelling::closest(extra, choices.map(String::as_str)) {
            message.push_str(&format!("\n  = did you mean `{name}`?"));
        }
        return Err(message);
    }
    if !rest {
        if let Some(missing) = expected.iter().find(|name| !actual.contains_key(*name)) {
            return Err(format!("missing field {missing} in {label}"));
        }
    }
    Ok(())
}
