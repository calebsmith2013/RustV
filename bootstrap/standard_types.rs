// SPDX-License-Identifier: GPL-3.0-only
//! Standard signatures are extracted from the same exports as the reference.
//! They travel in the compiler, including the seed. Parse only the signatures
//! used by this compilation and instantiate generics separately on each call.
use super::{Header, Shape};
use std::sync::OnceLock;

struct Signature {
    module: &'static str,
    name: &'static str,
    types: &'static str,
    parsed: OnceLock<Header>,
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

fn parse(types: &str) -> Header {
    // The public catalog uses single capital letters for generic slots.
    // A source parameter list takes precedence over the order of use.
    let (declared, types) = columns(types);
    let mut variables = declared
        .map(|names| names.split(',').collect::<Vec<_>>())
        .unwrap_or_default();
    for word in types.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if word.len() == 1 && word.as_bytes()[0].is_ascii_uppercase() && !variables.contains(&word)
        {
            variables.push(word);
        }
    }
    let mut fields = types.split('\t').map(|field| {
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
        bounds: vec![],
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

pub(super) fn header(target: &str) -> Option<&'static Header> {
    let key = standard_name(target)?;
    let table = catalog();
    let i = table
        .binary_search_by(|item| (item.module, item.name).cmp(&key))
        .ok()?;
    let signature = &table[i];
    Some(signature.parsed.get_or_init(|| {
        let mut header = parse(signature.types);
        if signature.module == "json" && header.variables == 1 {
            header.bounds.push((0, "json".into()));
        }
        header
    }))
}

pub(super) fn misspelling(target: &str) -> Option<String> {
    let (module, name) = standard_name(target)?;
    if module == "core" {
        return None;
    }
    let choices = catalog()
        .iter()
        .filter(|s| s.module == module)
        .map(|s| s.name);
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
    let choices = catalog()
        .iter()
        .filter(|s| s.module == module)
        .map(|s| s.name);
    if core {
        Err(super::super::spelling::unknown(
            "function",
            name,
            locals.chain(choices),
        ))
    } else {
        Err(misspelling(target).unwrap_or_else(|| format!("unknown call `{label}`")))
    }
}
