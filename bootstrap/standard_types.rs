// SPDX-License-Identifier: GPL-3.0-only
//! Standard signatures are extracted from the same exports as the reference.
//! They travel in the compiler, including the seed. Parse only the signatures
//! used by this compilation and instantiate generics separately on each call.
use super::{Header, Shape};
use std::sync::OnceLock;

struct Record {
    name: &'static str,
    fields: &'static str,
    parsed: OnceLock<Vec<(&'static str, Shape)>>,
}

// Avoid parsing every SDK field at startup. Recursive fields such as the
// iterator tail look up the name only, never the containing layout.
fn record(name: &str) -> Option<&'static Record> {
    if !name.contains('.') && !matches!(name, "Space" | "Mount") {
        return None;
    }
    static RECORDS: OnceLock<Vec<Record>> = OnceLock::new();
    let table = RECORDS.get_or_init(|| {
        include_str!("records.api")
            .lines()
            .filter_map(|line| {
                let (name, fields) = line.strip_prefix("record\t")?.split_once('\t')?;
                Some(Record {
                    name,
                    fields,
                    parsed: OnceLock::new(),
                })
            })
            .collect()
    });
    let index = table.binary_search_by_key(&name, |r| r.name).ok()?;
    Some(&table[index])
}

// A handle can be opaque to field lookup and still have a known type.
// Keep the surrounding generic and callback structure, including the
// payload in types such as task.Receiver<T>. Index only on first use.
pub(super) fn type_name(module: &str, member: &str) -> Option<&'static str> {
    let key = format!("{module}.{member}");
    if let Some(entry) = record(&key) {
        return Some(entry.name);
    }
    static TYPES: OnceLock<Vec<&'static str>> = OnceLock::new();
    let names = TYPES.get_or_init(|| {
        let mut names = catalog()
            .iter()
            .flat_map(|entry| entry.types.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '.')))
            .filter(|word| word.contains('.'))
            .collect::<Vec<_>>();
        names.sort_unstable();
        names.dedup();
        names
    });
    names.binary_search(&key.as_str()).ok().map(|i| names[i])
}

pub(super) fn fields(name: &str) -> Option<&'static [(&'static str, Shape)]> {
    let record = record(name)?;
    Some(record.parsed.get_or_init(|| {
        let mut variables = vec![];
        collect_parameters(record.fields, &mut variables);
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
    callbacks: OnceLock<Vec<(usize, usize)>>,
}

fn catalog() -> &'static [Signature] {
    static TABLE: OnceLock<Vec<Signature>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("standard.api")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| {
                let (module, rest) = line.split_once('\t').unwrap();
                let (name, types) = rest.split_once('\t').unwrap();
                Signature {
                    module,
                    name,
                    types,
                    parsed: OnceLock::new(),
                    callbacks: OnceLock::new(),
                }
            })
            .collect()
    })
}

fn columns(types: &str) -> (Option<&str>, &str) {
    match types.strip_prefix('<').and_then(|s| s.split_once(">\t")) {
        Some((names, rest)) => (Some(names), rest),
        None => (None, types),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn editor_signatures() -> impl Iterator<Item = (String, &'static str)> {
    catalog().iter().map(|entry| {
        let name = if entry.module == "core" {
            entry.name.to_owned()
        } else {
            format!("{}.{}", entry.module, entry.name)
        };
        (name, columns(entry.types).1)
    })
}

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
        parameter_names: vec![],
        definition: None,
        variables: variables.len(),
        bounds,
        member: None,
        params: fields.collect(),
        output,
    }
}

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

struct Labels {
    name: &'static str,
    args: &'static str,
    parsed: OnceLock<Vec<String>>,
}

// The same labels appear in completions, signature help and the reference.
// Allocate parameter strings only when a call actually uses labels.
pub(crate) fn standard_labels(name: &str) -> Option<&'static [String]> {
    if !name.contains('.') { return None; }
    static NAMES: OnceLock<Vec<Labels>> = OnceLock::new();
    let table = NAMES.get_or_init(|| {
        include_str!("lsp/catalog.api")
            .lines()
            .filter_map(|line| line.strip_prefix("args\t"))
            .map(|line| {
                let (name, args) = line.split_once('\t').unwrap_or((line, ""));
                Labels { name, args, parsed: OnceLock::new() }
            })
            .collect()
    });
    let row = &table[table.binary_search_by_key(&name, |row| row.name).ok()?];
    Some(row.parsed.get_or_init(|| row.args.split_whitespace().map(str::to_owned).collect()))
}

pub(crate) fn operation_labels(target: &str) -> Option<&'static [String]> {
    let (module, item) = standard_name(target)?;
    if module == "core" { return None; }
    standard_labels(&format!("{module}.{item}"))
}

fn signature(target: &str) -> Option<&'static Signature> {
    let key = standard_name(target)?;
    let table = catalog();
    let i = table
        .binary_search_by(|item| (item.module, item.name).cmp(&key))
        .ok()?;
    Some(&table[i])
}

impl Signature {
    fn header(&'static self) -> &'static Header {
        self.parsed.get_or_init(|| {
            let mut header = parse(self.types);
            if self.module == "json" && header.variables == 1 {
                header.bounds.push((0, "json".into()));
            }
            header
        })
    }
}

pub(super) fn header(target: &str) -> Option<&'static Header> {
    Some(signature(target)?.header())
}

pub(crate) fn operation_names(module: &str) -> impl Iterator<Item = &'static str> + '_ {
    catalog()
        .iter()
        .filter(move |s| s.module == module)
        .map(|s| s.name)
}

// Only a declared parameter list specifies a stable order for explicit
// arguments. An inferred list from a host signature is insufficient.
pub(crate) fn explicit_parameters(target: &str) -> Option<(&'static str, &'static str, usize)> {
    let entry = signature(target)?;
    let declared = columns(entry.types).0?;
    Some((entry.module, entry.name, declared.split(',').count()))
}

pub(crate) fn operation_layout(target: &str) -> Option<(usize, &'static [(usize, usize)])> {
    let entry = signature(target)?;
    let inputs = &entry.header().params;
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

pub(super) fn misspelling(target: &str) -> Option<String> {
    let (module, name) = standard_name(target)?;
    if module == "core" {
        return None;
    }
    let choices = operation_names(module);
    let best = super::super::spelling::closest(name, choices)?;
    Some(format!(
        "unknown call `{module}.{name}`\n  = did you mean `{best}`?"
    ))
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
    let label = if core {
        name.into()
    } else {
        format!("{module}.{name}")
    };
    if let Some(header) = header(target) {
        let expected = header.params.len();
        if count != expected {
            let wanted = super::super::declarations::arguments(expected);
            return Err(format!("{label} expects {wanted}, got {count}"));
        }
        return Ok(());
    }
    let choices = operation_names(module);
    if core {
        Err(super::super::spelling::unknown(
            "function",
            name,
            locals.chain(choices.map(|name| -> &'a str { name })),
        ))
    } else {
        Err(misspelling(target).unwrap_or_else(|| format!("unknown call `{label}`")))
    }
}
