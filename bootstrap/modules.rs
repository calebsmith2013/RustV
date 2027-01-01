// SPDX-License-Identifier: GPL-3.0-only
//! Bind local namespaces before constant folding and callback discovery.
//! All targets, including the interpreter, consume the same bound tokens.
//! Keep the original byte offset for every surviving source word.
use super::constants::Source;
#[cfg(not(rv_scanner))]
use super::spelling;
#[cfg(not(rv_scanner))]
use std::collections::{BTreeMap, BTreeSet};

type Checked<T> = std::result::Result<T, (usize, usize, String)>;
#[cfg(rv_scanner)]
use super::scanner;

#[cfg(rv_scanner)]
pub(super) fn standard(name: &str) -> String {
    scanner::rv_module_standard(name.into())
}

#[cfg(rv_scanner)]
pub(super) fn uses(files: &[Source], module: &str) -> bool {
    files.iter().any(|source| {
        scanner::rv_module_uses(source.words.len() as u64, module.into(), |i| {
            word(&source.words, i as usize).into()
        })
    })
}

#[cfg(rv_scanner)]
pub(super) fn symbol(module: &str, name: &str) -> String {
    scanner::rv_module_symbol(module.into(), name.into())
}

#[cfg(rv_scanner)]
pub(super) fn interface_item(target: &str) -> Option<(&str, &str)> {
    let (start, end) = scanner::rv_module_interface(target.into())?;
    Some((&target[start as usize..end as usize], &target[end as usize + 1..]))
}

#[cfg(rv_scanner)]
pub(super) fn display(message: String) -> String {
    scanner::rv_module_display(message)
}

#[cfg(rv_scanner)]
pub(super) fn ident(name: &str) -> bool {
    scanner::rv_identifier_spelling(name.into())
}

#[cfg(rv_scanner)]
pub(super) fn bind(
    files: &mut [Source],
    interfaces: &[&str],
    packages: &super::package_scope::Packages,
    scope: &super::package_scope::Modules,
    owners: &[&str],
) -> Checked<String> {
    // Most compilations do not need a module pass. Keep this allocation
    // guard in sync with the seed before transferring the token buffers.
    if interfaces.is_empty() && !files.iter().any(|f| {
        word(&f.words, 0) == "module"
            || f.words.windows(2).any(|w| w[0] == "use" && w[1] == "local")
    }) {
        return Ok(String::new());
    }
    let plan = super::constants::with_files(files, |inputs| scanner::rv_module_bind(
        inputs,
        scanner::RvList::new(interfaces.iter().map(|name| name.to_string()).collect()),
        |file, name| scope.namespace(owners[file as usize], &name),
        |file, key, name| scope.resolve(packages, owners[file as usize], key.as_deref(), &name),
    )).map_err(|(file, index, message)| (file as usize, index as usize, message))?;
    super::constants::apply_layouts(files, plan.p_edits);
    Ok(plan.p_imports)
}

#[cfg(not(rv_scanner))]
type Members = BTreeMap<String, bool>;
#[cfg(not(rv_scanner))]
const PREFIX: &str = "__rv_local_";
#[cfg(not(rv_scanner))]
const STANDARD: &str = "__rv_local_std_";
#[cfg(not(rv_scanner))]
const PACKAGE: &str = "__rv_local_pkg_";

#[cfg(not(rv_scanner))]
pub(super) fn standard(name: &str) -> String {
    format!("{STANDARD}{name}")
}

#[cfg(not(rv_scanner))]
pub(super) fn uses(files: &[Source], module: &str) -> bool {
    files.iter().any(|source| {
        let w = &source.words;
        let mut i = if word(w, 0) == "module" { 3 } else { 0 };
        while word(w, i) == "use" {
            if word(w, i + 1) == "std" && word(w, i + 2) == module {
                return true;
            }
            i += 1;
            while i < w.len() && word(w, i) != ";" { i += 1; }
            i += 1;
        }
        false
    })
}

#[cfg(not(rv_scanner))]
#[derive(Default)]
struct Header {
    namespace: String,
    imports: BTreeMap<String, (String, usize)>,
    external: BTreeSet<String>,
    omit: BTreeSet<usize>,
    // A record field or variant can have the same name as a module item.
    literal_names: BTreeSet<usize>,
    body: usize,
}

#[cfg(not(rv_scanner))]
pub(super) fn symbol(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.to_owned()
    } else if module.contains('.') {
        let encoded = module.replace('_', "_u").replace('.', "_p").replace('-', "_d");
        symbol(&format!("{PACKAGE}{encoded}"), name)
    } else {
        format!("{PREFIX}{}_{module}_{name}", module.len())
    }
}

// A namespaced item stores the byte length of its module before its
// spelling. Module names can contain underscores.
#[cfg(not(rv_scanner))]
fn split_symbol(rest: &str) -> Option<(&str, &str)> {
    let (length, tail) = rest.split_once('_')?;
    let (owner, item) = tail.split_at_checked(length.parse().ok()?)?;
    Some((owner, item.strip_prefix('_')?))
}

// Standard declarations imported for trait checking still use the public
// argument labels, even though their bound names look like local items.
#[cfg(not(rv_scanner))]
pub(super) fn interface_item(target: &str) -> Option<(&str, &str)> {
    let (module, item) = split_symbol(target.strip_prefix("rv_")?.strip_prefix(PREFIX)?)?;
    Some((module.strip_prefix(STANDARD)?, item))
}

#[cfg(not(rv_scanner))]
pub(super) fn display(message: String) -> String {
    if !message.contains(PREFIX) {
        return message;
    }
    let mut out = String::new();
    let mut text = message.as_str();
    while let Some((before, rest)) = text.split_once(PREFIX) {
        out.push_str(before);
        if let Some((name, after)) = split_symbol(rest) {
            if let Some(path) = name.strip_prefix(PACKAGE) {
                out.push_str(&path.replace("_p", ".").replace("_d", "-").replace("_u", "_"));
            } else {
                out.push_str(name.strip_prefix(STANDARD).unwrap_or(name));
            }
            out.push('.');
            text = after;
            continue;
        }
        out.push_str(PREFIX);
        text = rest;
    }
    out.push_str(text);
    out
}

fn word(words: &[String], index: usize) -> &str {
    words.get(index).map(String::as_str).unwrap_or("")
}
#[cfg(not(rv_scanner))]
pub(super) fn ident(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric())
}
#[cfg(not(rv_scanner))]
fn valid(name: &str) -> bool {
    ident(name)
        && !matches!(
            name,
            "_" | "use"
                | "local"
                | "module"
                | "pub"
                | "as"
                | "fn"
                | "struct"
                | "enum"
                | "let"
                | "mut"
                | "return"
                | "const"
                | "match"
                | "if"
                | "else"
                | "true"
                | "false"
                | "for"
                | "in"
                | "while"
                | "break"
                | "continue"
                | "spawn"
                | "json"
                | "copy"
                | "eq"
                | "unit"
                | "bool"
                | "text"
                | "int"
                | "i64" | "i32" | "i16" | "i8" | "u32" | "u16" | "u8"
                | "f32"
                | "f64"
                | "array"
                | "list"
                | "map"
                | "set"
                | "option"
                | "box"
                | "result"
                | "bytes"
                | "path"
        )
}

#[cfg(not(rv_scanner))]
fn header(words: &[String], file: usize, interfaces: &[&str], packages: &super::package_scope::Packages,
          scope: &super::package_scope::Modules, owner: &str) -> Checked<Header> {
    let at = |n| word(words, n);
    let mut h = Header::default();
    let mut names = BTreeSet::new();
    let mut i = 0;
    if at(0) == "module" {
        if !valid(at(1)) || at(1).len() > 96 {
            return Err((
                file,
                1,
                "expected a module name of up to 96 characters".into(),
            ));
        }
        if at(2) != ";" {
            return Err((file, 2, "expected ; after module name".into()));
        }
        h.namespace = scope.namespace(owner, at(1));
        h.omit.extend(0..3);
        i = 3;
    }
    while at(i) == "use" {
        let start = i;
        let kind = at(i + 1);
        if kind == "local" {
            let key = (at(i + 3) == ".").then(|| at(i + 2));
            let pos = i + if key.is_some() { 4 } else { 2 };
            let name = at(pos);
            if !valid(name) {
                return Err((file, pos, "expected a local module name".into()));
            }
            let resolved = scope.resolve(packages, owner, key, name)
                .map_err(|reason| (file, i + 2, reason))?;
            i = pos + 1;
            let alias = if at(i) == "as" {
                i += 2;
                at(i - 1)
            } else {
                name
            };
            if !valid(alias) || alias == "lantern" || !names.insert(alias) {
                return Err((
                    file,
                    i - 1,
                    format!("duplicate or reserved module alias {alias}"),
                ));
            }
            if at(i) != ";" {
                return Err((file, i, "expected ; after local import".into()));
            }
            h.imports
                .insert(alias.to_owned(), (resolved, pos));
            i += 1;
            h.omit.extend(start..i);
        } else {
            // Leave all non-local import syntax to the regular parser.
            let name = if matches!(kind, "rust" | "sdk" | "std") {
                i + 2
            } else {
                i + 1
            };
            let mut imported = vec![name];
            i += 1;
            while i < words.len() && at(i) != ";" {
                if at(i) == "as" {
                    imported.push(i + 1);
                }
                i += 1;
            }
            for pos in imported {
                if h.imports.contains_key(at(pos)) {
                    return Err((
                        file,
                        pos,
                        format!("duplicate or reserved module alias {}", at(pos)),
                    ));
                }
                names.insert(at(pos));
                h.external.insert(at(pos).to_owned());
                if kind == "std" && interfaces.contains(&at(name)) {
                    h.imports.insert(at(pos).to_owned(), (standard(at(name)), name));
                }
            }
            if i < words.len() {
                i += 1;
            }
        }
    }
    h.body = i;
    Ok(h)
}

// Protect field declarations and enum case tags without interpreting their
// types. Nested generic arguments and callback signatures are not field names.
#[cfg(not(rv_scanner))]
fn data_names(words: &[String], start: usize, names: &mut BTreeSet<usize>) {
    let enumeration = word(words, start) == "enum";
    let mut depth = 0usize;
    let mut angle = 0usize;
    for i in start + 2..words.len() {
        let here = word(words, i);
        let prev = word(words, i - 1);
        let next = word(words, i + 1);
        match here {
            "<" => angle += 1,
            ">" if prev != "-" => angle = angle.saturating_sub(1),
            "{" | "(" | "[" => depth += 1,
            "}" | ")" | "]" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            ";" => break,
            _ if angle == 0 && ident(here) => {
                let variant = enumeration && depth == 1 && matches!(prev, "{" | ",");
                let field = depth == if enumeration { 2 } else { 1 }
                    && matches!(next, "," | ")" | "}")
                    && (ident(prev) || matches!(prev, ">" | ")"));
                if variant || field {
                    names.insert(i);
                }
            }
            _ => (),
        }
    }
}

#[cfg(not(rv_scanner))]
fn collect(words: &[String], file: usize, h: &mut Header, members: &mut Members) -> Checked<()> {
    let mut depth = 0usize;
    let mut public = false;
    for i in h.body..words.len() {
        let here = word(words, i);
        match here {
            "{" | "(" | "[" => depth += 1,
            "}" | ")" | "]" => depth = depth.saturating_sub(1),
            _ if depth != 0 => (),
            "pub" if !public => {
                public = true;
                h.omit.insert(i);
            }
            "copy" | "eq" | "ord" | "hash" | "json" | "csv" | "sparse" => (),
            "type" if !matches!(word(words, i + 2), "=" | "<") => (),
            "fn" if word(words, i + 1) == "(" => (),
            "const" if i > 0 && matches!(word(words, i - 1), "<" | ",") => (),
            "fn" | "const" | "struct" | "enum" | "type" | "trait" => {
                let name = word(words, i + 1);
                if !valid(name) {
                    return Err((
                        file,
                        i + 1,
                        format!("expected a module item name after {here}"),
                    ));
                }
                if members.insert(name.to_owned(), public).is_some() {
                    return Err((
                        file,
                        i + 1,
                        format!("duplicate declaration {}.{name}", h.namespace),
                    ));
                }
                public = false;
                if here == "struct" || here == "enum" {
                    data_names(words, i, &mut h.literal_names);
                }
            }
            _ if public => {
                return Err((
                    file,
                    i,
                    "expected fn, const, struct, enum or type after pub".into(),
                ))
            }
            _ => (),
        }
    }
    if public {
        return Err((file, words.len(), "missing declaration after pub".into()));
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
pub(super) fn bind(files: &mut [Source], interfaces: &[&str], packages: &super::package_scope::Packages,
                   scope: &super::package_scope::Modules, owners: &[&str]) -> Checked<String> {
    let application_files = files.len() - interfaces.len();
    let mut imports = String::new();
    if interfaces.is_empty() && !files.iter().any(|f| {
        word(&f.words, 0) == "module"
            || f.words.windows(2).any(|w| w[0] == "use" && w[1] == "local")
    }) {
        return Ok(imports);
    }
    let mut modules = BTreeMap::<String, Members>::new();
    let mut headers = vec![];
    for (file, source) in files.iter().enumerate() {
        if let Some(token) = source.words.iter().position(|w| w.starts_with(PREFIX)) {
            return Err((
                file,
                token,
                format!("names beginning with {PREFIX} are reserved for local modules"),
            ));
        }
        let mut h = header(&source.words, file, interfaces, packages, scope, owners[file])?;
        if file >= application_files {
            h.namespace = standard(interfaces[file - application_files]);
        }
        if !h.namespace.is_empty() {
            let members = modules.entry(h.namespace.clone()).or_default();
            collect(&source.words, file, &mut h, members)?;
            if let Some(module) = h.namespace.strip_prefix(STANDARD) {
                imports.push_str(&format!("#[allow(unused_imports)] use rustv_modules::{module}::{{"));
                for (name, public) in members {
                    *public = true;
                    imports.push_str(&format!("rv_{name} as rv_{},", symbol(&h.namespace, name)));
                }
                imports.push_str("};\n");
            }
        }
        headers.push(h);
    }
    for (file, (source, h)) in files.iter_mut().zip(headers).enumerate() {
        for (name, pos) in h.imports.values() {
            if !modules.contains_key(name) {
                return Err((
                    file,
                    *pos,
                    spelling::unknown("local module", name, modules.keys().map(String::as_str)),
                ));
            }
        }
        let own = modules.get(&h.namespace);
        if own.is_none() && h.imports.is_empty() {
            continue;
        }
        let mut out = Source::default();
        let mut push = |text: String, i: usize| {
            out.words.push(text);
            out.starts.push(source.starts[i]);
        };
        let at = |i| word(&source.words, i);
        let mut i = 0;
        let mut braces = vec![];
        while i < source.words.len() {
            if h.omit.contains(&i) {
                i += 1;
                continue;
            }
            let name = at(i);
            let prev = if i > 0 { at(i - 1) } else { "" };
            let after_path = prev == "." || i >= 2 && prev == ":" && at(i - 2) == ":";
            if matches!(name, "{" | "(" | "[") {
                braces.push(name == "{" && after_path);
            }
            if matches!(name, "}" | ")" | "]") {
                braces.pop();
            }
            let method = prev == "fn" && !braces.is_empty();
            if i >= h.body && !after_path && !method && !h.literal_names.contains(&i) {
                if at(i + 1) == "." {
                    if let Some((module, _)) = h.imports.get(name) {
                        let member = at(i + 2);
                        let exports = &modules[module];
                        match exports.get(member) {
                            None => {
                                let options = exports
                                    .iter()
                                    .filter(|(_, public)| **public || *module == h.namespace)
                                    .map(|(k, _)| k.as_str());
                                let error = spelling::unknown(
                                    &format!("member of module {}", module.strip_prefix(STANDARD).unwrap_or(module)),
                                    member,
                                    options,
                                );
                                return Err((file, i + 2, error));
                            }
                            Some(false) if *module != h.namespace => {
                                return Err((file,i+2,format!("{module}.{member} is private\n  = add \x60pub\x60 to its declaration to share it")));
                            }
                            _ => (),
                        }
                        push(symbol(module, member), i + 2);
                        i += 3;
                        continue;
                    }
                }
                if own.is_some_and(|items| items.contains_key(name)) {
                    let named = braces.last() == Some(&true) && matches!(prev, "{" | ",");
                    // Keep named labels public. Expand shorthand to make the
                    // field name and the local variable independent.
                    if named && matches!(at(i + 1), "," | "}") {
                        push(name.to_owned(), i);
                        push(":".into(), i);
                    }
                    let label = (named || matches!(prev, "(" | ",")) && at(i + 1) == ":" && at(i + 2) != ":";
                    let external = at(i + 1) == "." && h.external.contains(name);
                    if !label && !external {
                        push(symbol(&h.namespace, name), i);
                        i += 1;
                        continue;
                    }
                }
            }
            push(name.to_owned(), i);
            i += 1;
        }
        *source = out;
    }
    Ok(imports)
}
