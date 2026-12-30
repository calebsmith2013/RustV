// SPDX-License-Identifier: GPL-3.0-only
//! Standard signatures are extracted from the same exports as the reference.
//! They travel in the compiler, including the seed. Parse only the signatures
//! used by this compilation and instantiate generics separately on each call.
use super::{Header, Shape};
use std::sync::OnceLock;

#[cfg(rv_scanner)]
use super::super::scanner;
#[path = "catalog_index.rs"]
mod catalog_index;
use catalog_index::Index;

static SIGNATURES: Index<Signature> = Index::new(include_str!("standard.api"));
static LABELS: Index<Vec<String>> = Index::new(include_str!("lsp/catalog.api"));
static RECORDS: Index<Record> = Index::new(include_str!("records.api"));
static TYPES: Index<LibraryType> = Index::new(include_str!("library_types.api"));

struct Record {
    fields: &'static str,
    parsed: OnceLock<Vec<(&'static str, Shape)>>,
}

// Avoid parsing every SDK field at startup. Recursive fields such as the
// iterator tail look up the name only, never the containing layout.
fn record(name: &str) -> Option<&'static Record> {
    if !name.contains('.') && !matches!(name, "Space" | "Mount") {
        return None;
    }
    RECORDS.find("record", name, |(_, _, fields)| Record {
        fields, parsed: OnceLock::new(),
    })
}

// Handles have a name and type parameters even when they expose no
// fields. Keep their type identity in the same index as record names.
pub(super) struct LibraryType {
    pub name: String,
    pub bounds: Vec<(usize, String)>,
    pub defaults: Vec<&'static str>,
    comparison: Option<&'static str>,
    slots: usize,
}

#[cfg(rv_scanner)]
fn catalog_slots<'a>(
    row: &'a str,
    mut emit: impl FnMut(super::super::scanner::rv_CatalogPart, usize, &'a str),
) -> usize {
    super::super::scanner::rv_catalog_slots(
        row.len() as u64,
        |at| u64::from(row.as_bytes()[at as usize]),
        |kind, slot, start, end| emit(kind, slot as usize, &row[start as usize..end as usize]),
    ) as usize
}

pub(super) fn library_type(module: &str, name: &str) -> Option<&'static LibraryType> {
    TYPES.find(module, name, |(module, name, declaration)| {
        let (declaration, comparison) = declaration.split_once('\t')
            .map_or((declaration, None), |(params, kind)| (params, Some(kind)));
        #[cfg(rv_scanner)]
        {
            use super::super::scanner::rv_CatalogPart as Part;
            let mut defaults = Vec::new();
            let mut bounds = Vec::new();
            let slots = catalog_slots(declaration, |part, index, word| match part {
                Part::v_Name => {}
                Part::v_Bound => bounds.push((index, word.to_owned())),
                Part::v_Default => defaults.push(word),
            });
            LibraryType { name: format!("{module}.{name}"), bounds, defaults, comparison, slots }
        }
        #[cfg(not(rv_scanner))]
        {
            let mut entry = LibraryType {
                name: format!("{module}.{name}"), bounds: vec![], defaults: vec![], comparison, slots: 0,
            };
            if declaration != "-" {
                for slot in declaration.split(',') {
                    let spec = if let Some((param, default)) = slot.split_once('=') {
                        entry.defaults.push(default);
                        param
                    } else { slot };
                    if let Some((_, bounds)) = spec.split_once(':') {
                        entry.bounds.extend(bounds.split('+').map(|b| (entry.slots, b.to_owned())));
                    }
                    entry.slots += 1;
                }
            }
            entry
        }
    })
}

// The catalog records declarations written in RustV. Native handles
// without a declared comparison still rely on their backend implementation.
#[cfg(rv_scanner)]
pub(crate) fn comparison_bound(name: &str, bound: &str) -> Option<bool> {
    let (module, name) = name.split_once('.')?;
    let kind = library_type(module, name)?.comparison;
    super::super::scanner::rv_catalog_comparison(kind.map(str::to_owned), bound.to_owned())
}

#[cfg(not(rv_scanner))]
pub(crate) fn comparison_bound(name: &str, bound: &str) -> Option<bool> {
    if !matches!(bound, "eq" | "ord" | "<=") { return None; }
    let (module, name) = name.split_once('.')?;
    let kind = library_type(module, name)?.comparison?;
    Some(kind == "ord" || bound == "eq" && kind == "eq")
}

pub(super) fn check_type(
    module: &str, name: &str, arity: usize,
) -> Result<&'static LibraryType, (&'static str, String)> {
    let Some(entry) = library_type(module, name) else {
        let candidates = TYPES.iter().filter(|&(owner, _, _)| owner == module).map(|(_, name, _)| name);
        let best = super::super::spelling::closest(name, candidates);
        #[cfg(rv_scanner)]
        let message = catalog_missing(CatalogName::v_Type, module, name, best);
        #[cfg(not(rv_scanner))]
        let message = {
            let mut message = format!("unknown type `{module}.{name}`");
            if let Some(best) = best {
                message.push_str(&format!("\n  = did you mean `{module}.{best}`?"));
            }
            message
        };
        return Err(("E0412", message));
    };
    #[cfg(rv_scanner)]
    {
        let issue = super::super::scanner::rv_catalog_arity(
            entry.slots as u64, entry.defaults.len() as u64, arity as u64, || entry.name.clone(),
        );
        if issue.is_empty() { Ok(entry) } else { Err(("E0107", issue)) }
    }
    #[cfg(not(rv_scanner))]
    {
        let min = entry.slots - entry.defaults.len();
        let max = entry.slots;
        if (min..=max).contains(&arity) { return Ok(entry); }
        let expected = if min == max { max.to_string() } else { format!("{min} or {max}") };
        let plural = if max == 1 { "" } else { "s" };
        Err(("E0107", format!("{} expects {expected} type argument{plural}, got {arity}", entry.name)))
    }
}

#[cfg(rv_scanner)]
use super::super::scanner::rv_CatalogName as CatalogName;

#[cfg(rv_scanner)]
fn catalog_missing(kind: CatalogName, owner: &str, name: &str, best: Option<&str>) -> String {
    super::super::scanner::rv_catalog_missing(
        kind, owner.to_owned(), name.to_owned(), best.map(str::to_owned),
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn editor_types() -> impl Iterator<Item = (String, String)> {
    TYPES.iter().map(|(module, name, params)| {
        let (params, comparison) = params.split_once('\t').unwrap_or((params, ""));
        let path = format!("{module}.{name}");
        let detail = if params == "-" {
            path.clone()
        } else {
            let slots = params.replace(',', ", ").replace(':', ": ").replace('=', " = ");
            format!("{path}<{slots}>")
        };
        let detail = if comparison == "ord" { format!("ord {detail}") } else { detail };
        (path, detail)
    })
}

pub(super) fn fields(name: &str) -> Option<&'static [(&'static str, Shape)]> {
    let record = record(name)?;
    // A known record with no public fields must reject any projection.
    // Returning None would leave field resolution to the backend.
    if record.fields.is_empty() { return Some(&[]); }
    Some(record.parsed.get_or_init(|| {
        #[cfg(rv_scanner)]
        let (variables, _) = catalog_parameters(None, record.fields);
        #[cfg(not(rv_scanner))]
        let variables = {
            let mut variables = vec![];
            collect_parameters(record.fields, &mut variables);
            variables
        };
        record
            .fields
            .split('\t')
            .map(|field| {
                let (ty, label) = field.rsplit_once(' ').unwrap();
                let shape = super::super::lex(ty, &mut vec![])
                    .map(|tokens| Shape::read(&tokens, &variables, None))
                    .unwrap_or_default();
                (label, shape)
            })
            .collect()
    }))
}

struct Signature {
    module: &'static str,
    name: &'static str,
    types: &'static str,
    parsed: OnceLock<Header>,
    #[cfg(rv_scanner)]
    callbacks: OnceLock<CallbackLayout>,
    #[cfg(not(rv_scanner))]
    callbacks: OnceLock<Vec<(usize, usize)>>,
}

fn columns(types: &str) -> (Option<&str>, &str) {
    match types.strip_prefix('<').and_then(|s| s.split_once(">\t")) {
        Some((names, rest)) => (Some(names), rest),
        None => (None, types),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn editor_signatures() -> impl Iterator<Item = (String, &'static str)> {
    SIGNATURES.iter().map(|(module, name, types)| {
        let module = module.strip_prefix("sdk/").unwrap_or(module);
        let name = if module == "core" {
            name.to_owned()
        } else {
            format!("{module}.{name}")
        };
        (name, columns(types).1)
    })
}

#[cfg(all(rv_scanner, not(target_arch = "wasm32")))]
pub(crate) fn editor_signature_types(name: &str) -> Option<(Option<&'static str>, &'static str)> {
    let (module, item) = name.split_once('.').unwrap_or(("core", name));
    Some(columns(find_signature(module, item)?.types))
}

// Read a single public field from the existing index. Keep the
// catalog spelling, including qualifiers and generic arguments.
#[cfg(all(rv_scanner, not(target_arch = "wasm32")))]
pub(crate) fn editor_field_type(owner: &str, field: &str) -> Option<(&'static str, bool)> {
    let ty = record(owner)?.fields.split('\t').find_map(|entry| {
        let (ty, name) = entry.rsplit_once(' ')?;
        (name == field).then_some(ty)
    })?;
    let single = owner.split_once('.').and_then(|(group, name)| library_type(group, name))
        .is_some_and(|info| info.slots == 1);
    Some((ty, single))
}

#[cfg(rv_scanner)]
fn catalog_parameters<'a>(
    declared: Option<&'a str>,
    fields: &'a str,
) -> (Vec<&'a str>, Vec<(usize, String)>) {
    use super::super::scanner::{rv_catalog_signature, rv_CatalogPart as Part};
    let mut names = Vec::new();
    let mut bounds = Vec::new();
    if let Some(declaration) = declared {
        catalog_slots(declaration, |part, index, word| match part {
            Part::v_Name => names.push(word),
            Part::v_Bound => bounds.push((index, word.to_owned())),
            Part::v_Default => {}
        });
    }
    let explicit = names.len();
    rv_catalog_signature(
        fields.len() as u64,
        |at| u64::from(fields.as_bytes()[at as usize]),
        |at| {
            let name = &fields[at as usize..at as usize + 1];
            if !names[..explicit].contains(&name) {
                names.push(name);
            }
        },
    );
    (names, bounds)
}

#[cfg(not(rv_scanner))]
fn collect_parameters<'a>(types: &'a str, variables: &mut Vec<&'a str>) {
    for word in types.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if word.len() == 1 && word.as_bytes()[0].is_ascii_uppercase() && !variables.contains(&word)
        {
            variables.push(word);
        }
    }
}

fn parse(types: &str) -> Header {
    // The public catalog uses single capital letters for generic slots.
    // A source parameter list takes precedence over the order of use.
    let (declared, types) = columns(types);
    #[cfg(rv_scanner)]
    let (variables, bounds) = catalog_parameters(declared, types);
    #[cfg(not(rv_scanner))]
    let (variables, bounds) = {
        let mut variables = vec![];
        let mut bounds = vec![];
        if let Some(declared) = declared {
            for (slot, parameter) in declared.split(',').enumerate() {
                if let Some((name, required)) = parameter.split_once(':') {
                    variables.push(name);
                    bounds.extend(required.split('+').map(|bound| (slot, bound.to_owned())));
                } else {
                    variables.push(parameter);
                }
            }
        }
        collect_parameters(types, &mut variables);
        (variables, bounds)
    };
    let mut fields = types.split('\t').map(|field| {
        // The call site tracks mutability independently of payload types.
        let field = field.strip_prefix("mut ").unwrap_or(field);
        let Ok(tokens) = super::super::lex(field, &mut Vec::new()) else {
            return Shape::Opaque;
        };
        Shape::read(&tokens, &variables, None)
    });
    let output = fields.next().unwrap_or_default();
    Header {
        lengths: vec![],
        parameter_names: vec![],
        variables: variables.len(),
        bounds,
        applications: vec![],
        member: None,
        params: fields.collect(),
        output,
    }
}

#[cfg(rv_scanner)]
pub(crate) fn catalog_target(target: &str, modules_only: bool) -> Option<(&str, &str)> {
    let (first, end, item) = super::super::scanner::rv_catalog_target(
        target.len() as u64,
        modules_only,
        |i| target.as_bytes()[i as usize].into(),
    )?;
    let module = if end == 0 { "core" } else { &target[first as usize..end as usize] };
    Some((module, &target[item as usize..]))
}

#[cfg(rv_scanner)]
fn standard_name(target: &str) -> Option<(&str, &str)> {
    catalog_target(target, false)
}

#[cfg(not(rv_scanner))]
fn standard_name(target: &str) -> Option<(&str, &str)> {
    if let Some(name) = target.strip_prefix("rv_") {
        return Some(("core", name));
    }
    let (prefix, item) = target.split_once("::rv_")?;
    let module = match prefix {
        "lantern" => "lantern",
        "rustv_audio" => "audio",
        "rustv_parquet" => "parquet",
        _ => prefix.strip_prefix("rustv_modules::")?,
    };
    Some((module, item))
}

// The same labels appear in completions, signature help and the reference.
// Allocate parameter strings only when a call actually uses labels.
pub(crate) fn standard_labels(name: &str) -> Option<&'static [String]> {
    if !name.contains('.') { return None; }
    LABELS.find("args", name, |(_, _, labels)| {
        labels.split_whitespace().map(str::to_owned).collect()
    }).map(Vec::as_slice)
}

pub(super) fn operation_labels(target: &str) -> Option<&'static [String]> {
    let (module, item) = standard_name(target)?;
    if module == "core" { return None; }
    standard_labels(&format!("{module}.{item}"))
}

pub(crate) fn sdk_package(name: &str) -> bool {
    SIGNATURES.contains_module(&format!("sdk/{name}"))
}

pub(super) fn sdk_header(package: &str, item: &str) -> Option<&'static Header> {
    Some(find_signature(&format!("sdk/{package}"), item)?.header())
}

pub(super) fn check_sdk_call(package: &str, item: &str, count: usize) -> super::super::Result<()> {
    if let Some(header) = sdk_header(package, item) {
        return check_count(header, count, || format!("{package}.{item}"));
    }
    let group = format!("sdk/{package}");
    let best = super::super::spelling::closest(item, operation_names(&group));
    #[cfg(rv_scanner)]
    {
        Err(catalog_missing(CatalogName::v_Package, package, item, best))
    }
    #[cfg(not(rv_scanner))]
    {
        let mut message = format!("unknown SDK call `{package}.{item}`");
        if let Some(best) = best {
            message.push_str(&format!("\n  = did you mean `{package}.{best}`?"));
        }
        Err(message)
    }
}

fn signature(target: &str) -> Option<&'static Signature> {
    let (module, name) = standard_name(target)?;
    find_signature(module, name)
}

fn find_signature(module: &str, name: &str) -> Option<&'static Signature> {
    SIGNATURES.find(module, name, |(module, name, types)| Signature {
        module, name, types, parsed: OnceLock::new(), callbacks: OnceLock::new(),
    })
}

impl Signature {
    fn header(&'static self) -> &'static Header {
        self.parsed.get_or_init(|| parse(self.types))
    }
}

pub(super) fn header(target: &str) -> Option<&'static Header> {
    Some(signature(target)?.header())
}

pub(crate) fn operation_names(module: &str) -> impl Iterator<Item = &'static str> + '_ {
    SIGNATURES.iter()
        .filter(move |&(owner, _, _)| owner == module)
        .map(|(_, name, _)| name)
}

// Only a declared parameter list specifies a stable order for explicit
// arguments. An inferred list from a host signature is insufficient.
pub(crate) fn explicit_parameters(target: &str) -> Option<(&'static str, &'static str, usize)> {
    let entry = signature(target)?;
    let declared = columns(entry.types).0?;
    Some((entry.module, entry.name, declared.split(',').count()))
}

// Gather immutable and writable slots in one pass through a signature.
// Keep owned function fields out of both lists.
#[cfg(rv_scanner)]
#[derive(Default)]
struct CallbackLayout {
    slots: Vec<(usize, usize)>,
    actions: Vec<(usize, usize)>,
}

#[cfg(rv_scanner)]
impl Signature {
    fn callback_layout(&'static self) -> &'static CallbackLayout {
        self.callbacks.get_or_init(|| {
            let inputs = &self.header().params;
            let mut fields = columns(self.types).1.split('\t').skip(1);
            let mut layout = CallbackLayout::default();
            super::super::scanner::rv_catalog_callbacks(
                self.name.as_bytes()[0] as u64,
                inputs.len() as u64,
                |index| {
                    let field = fields.next().expect("input type from the catalog");
                    match &inputs[index as usize] {
                        Shape::Composite("fn", parts) => (parts.len() as u64, field.starts_with("mut fn(")),
                        _ => (0, false),
                    }
                },
                |index, arity, writable| {
                    let pair = (index as usize, arity as usize);
                    layout.slots.push(pair);
                    if writable { layout.actions.push(pair); }
                },
            );
            layout
        })
    }
}

// RustV modules lower stateful callbacks to RvAction. The host's retry
// functions and Lantern use their own async callback conventions.
pub(crate) fn action_arity(target: &str, position: usize) -> Option<usize> {
    if !target.starts_with("rustv_modules::") || target.starts_with("rustv_modules::task::") {
        return None;
    }
    let entry = signature(target)?;
    if !entry.types.contains("mut fn(") { return None; }
    #[cfg(rv_scanner)]
    {
        entry.callback_layout().actions.iter().find_map(|&(i, count)| (i == position).then_some(count))
    }
    #[cfg(not(rv_scanner))]
    {
        let field = columns(entry.types).1.split('\t').nth(position + 1)?;
        if !field.starts_with("mut fn(") { return None; }
        operation_layout(target)?.1.iter().find_map(|&(i, count)| (i == position).then_some(count))
    }
}

type OperationLayout = (usize, &'static [(usize, usize)]);

pub(crate) fn operation_layout(target: &str) -> Option<OperationLayout> {
    let entry = signature(target)?;
    let inputs = &entry.header().params;
    #[cfg(rv_scanner)]
    let callbacks = &entry.callback_layout().slots;
    #[cfg(not(rv_scanner))]
    let callbacks = entry.callbacks.get_or_init(|| {
        // Function fields of record constructors are owned values. Passing
        // one there must never borrow the body of a local closure.
        if entry.name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Vec::new();
        }
        inputs
            .iter()
            .enumerate()
            .filter_map(|(index, ty)| match ty {
                Shape::Composite("fn", parts) => Some((index, parts.len() - 1)),
                _ => None,
            })
            .collect()
    });
    Some((inputs.len(), callbacks))
}

// A saved function needs its arity now, even in an embedded module
// where unknown calls would normally be left for the host to resolve.
pub(crate) fn reference_layout(target: &str) -> super::super::Result<OperationLayout> {
    let Some((module, name)) = standard_name(target) else {
        return Err("expected a RustV or standard library function".into());
    };
    #[cfg(rv_scanner)]
    {
        use super::super::scanner::{rv_catalog_constructor, rv_catalog_reference};
        if rv_catalog_constructor(name.as_bytes().first().copied().unwrap_or(0) as u64) {
            return Err(rv_catalog_reference(module.to_owned(), name.to_owned(), None));
        }
        operation_layout(target).ok_or_else(|| {
            let best = super::super::spelling::closest(name, operation_names(module));
            rv_catalog_reference(module.to_owned(), name.to_owned(), best.map(str::to_owned))
        })
    }
    #[cfg(not(rv_scanner))]
    {
        if name.starts_with(|ch: char| ch.is_ascii_uppercase()) {
            return Err(format!("construct `{module}.{name}` with its fields before using it as a value"));
        }
        operation_layout(target).ok_or_else(|| {
            let mut message = format!("unknown function `{module}.{name}`");
            if let Some(best) = super::super::spelling::closest(name, operation_names(module)) {
                message.push_str(&format!("\n  = did you mean `{best}`?"));
            }
            message
        })
    }
}

pub(super) fn misspelling(target: &str) -> Option<String> {
    let (module, name) = standard_name(target)?;
    if module == "core" {
        return None;
    }
    let choices = operation_names(module);
    let best = super::super::spelling::closest(name, choices)?;
    #[cfg(rv_scanner)]
    {
        Some(catalog_missing(CatalogName::v_Operation, module, name, Some(best)))
    }
    #[cfg(not(rv_scanner))]
    {
        Some(format!(
            "unknown call `{module}.{name}`\n  = did you mean `{best}`?"
        ))
    }
}

// A matching call needs neither a display name nor a diagnostic.
fn check_count(header: &Header, count: usize, label: impl Fn() -> String) -> super::super::Result<()> {
    let expected = header.params.len();
    #[cfg(rv_scanner)]
    {
        let issue = super::super::scanner::rv_argument_issue(expected as u64, count as u64, false, label);
        if issue.is_empty() { Ok(()) } else { Err(issue) }
    }
    #[cfg(not(rv_scanner))]
    {
        if count != expected {
            let wanted = super::super::declarations::arguments(expected);
            return Err(format!("{} expects {wanted}, got {count}", label()));
        }
        Ok(())
    }
}

// Host modules may supply arbitrary functions to emit-module. A standalone
// project has the complete set of declarations plus the embedded catalog.
pub(super) fn check_call<'a>(
    target: &str,
    count: usize,
    locals: impl Iterator<Item = &'a str>,
) -> super::super::Result<()> {
    let Some((module, name)) = standard_name(target) else {
        return Ok(());
    };
    if target.contains("::v_") {
        return Ok(());
    }
    let core = module == "core";
    if let Some(header) = header(target) {
        return check_count(header, count, || {
            if core { name.to_owned() } else { format!("{module}.{name}") }
        });
    }
    let choices = operation_names(module);
    if core {
        Err(super::super::spelling::unknown(
            "function",
            name,
            locals.chain(choices.map(|name| -> &'a str { name })),
        ))
    } else {
        #[cfg(rv_scanner)]
        {
            let best = super::super::spelling::closest(name, choices);
            Err(catalog_missing(CatalogName::v_Operation, module, name, best))
        }
        #[cfg(not(rv_scanner))]
        {
            Err(misspelling(target).unwrap_or_else(|| format!("unknown call `{module}.{name}`")))
        }
    }
}
