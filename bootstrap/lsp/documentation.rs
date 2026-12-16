// SPDX-License-Identifier: GPL-3.0-only
//! Read the same selected sources, signatures and visibility as the editor.
//! The reference contains only project-owned declarations and relative paths.
use super::{
    super::{check_output, format, launch},
    index::{Definition, Document, Index, Key},
    project::Project,
    protocol::quote,
    reference, workspace, Result,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

const USAGE: &str =
    "usage: rustv doc [--private] [--json] [--check] [--locked] [--stdout | -o FILE] [PROJECT | SOURCE...]";
const JSON: &str = r#"{"format":"rustv-doc-v1","#;
pub(super) const HEADER: &str = "<!doctype html>\n<!-- RustV project reference v1 -->\n";

#[derive(Default)]
pub(super) struct TraitLinks {
    pub implements: BTreeSet<String>,
    pub implemented_by: BTreeSet<String>,
    pub supertraits: BTreeSet<String>,
    pub required_by: BTreeSet<String>,
}

pub(super) struct Item<'a> {
    pub doc: &'a Document,
    pub def: &'a Definition,
    pub kind: &'static str,
    pub owner: String,
    pub qualified: String,
    pub id: String,
    pub contract: String,
    pub links: TraitLinks,
    pub public: bool,
    pub file: String,
    pub line: usize,
}

pub(super) fn qualify(ns: &str, word: &str) -> String {
    if ns.is_empty() {
        word.to_owned()
    } else {
        format!("{ns}.{word}")
    }
}

fn owner(index: &Index, doc: &Document, def: &Definition) -> Option<(String, bool)> {
    let (ns, ty) = match &def.key {
        Key::Item(..) => return Some((String::new(), index.public(doc, def))),
        Key::Method(ns, ty, _) | Key::Variant(ns, ty, _) | Key::Field(ns, ty, _) => (ns, ty),
        _ => return None,
    };
    let record = ty.split("::").next()?;
    let (_, item) = index.find(&Key::Item(ns.clone(), record.into()))?;
    Some((qualify(ns, ty), item.public && index.public(doc, def)))
}

fn items<'a>(index: &'a Index, root: &Path, private: bool) -> Result<Vec<Item<'a>>> {
    let mut result = vec![];
    let mut seen = BTreeSet::new();
    for path in &index.owned {
        let doc = &index.files[path];
        let ns = &doc.namespace;
        let relative = path
            .strip_prefix(root)
            .ok()
            .or_else(|| path.file_name().map(Path::new))
            .and_then(Path::to_str)
            .ok_or("expected a UTF-8 source filename")?;
        let file = if cfg!(windows) {
            relative.replace('\\', "/")
        } else {
            relative.to_owned()
        };
        for def in &doc.definitions {
            let kind = match def.kind {
                6 if doc.associated(def) => "associated function",
                6 => "method",
                8 => "field",
                10 => "enum",
                11 => "trait",
                12 if ns.is_empty() && def.name == "main" => continue,
                12 => "function",
                14 => "constant",
                22 => "variant",
                23 => "struct",
                26 => "alias",
                _ => continue,
            };
            let Some((owner, public)) = owner(index, doc, def) else {
                continue;
            };
            if !private && !public {
                continue;
            }
            let qualified = if def.kind == 22 {
                format!("{owner}::{}", def.name)
            } else {
                qualify(if owner.is_empty() { ns } else { &owner }, &def.name)
            };
            let mut id = qualified.clone();
            if !seen.insert(id.clone()) {
                id = format!("{qualified}-{kind}");
                if !seen.insert(id.clone()) {
                    return Err(format!("duplicate declaration {qualified}"));
                }
            }
            let contract = match doc
                .contracts
                .get(&def.index)
                .and_then(|&pos| index.resolve(doc, pos))
            {
                Some(Key::Item(ns, ty)) => qualify(&ns, &ty),
                _ => String::new(),
            };
            let line = doc.lines.human(&doc.text, doc.offset(def.index)).0;
            result.push(Item {
                doc,
                def,
                kind,
                qualified,
                id,
                owner,
                contract,
                links: TraitLinks::default(),
                public,
                file: file.clone(),
                line,
            });
        }
    }
    result.sort_by(|a, b| {
        (&a.doc.namespace, &a.qualified, a.kind).cmp(&(&b.doc.namespace, &b.qualified, b.kind))
    });
    link_traits(index, &mut result);
    Ok(result)
}

// Read the implementation headers themselves. A marker trait or an impl
// using only defaults has no method declaration from which to infer a link.
// Both ends must be in the selected project and visibility level.
fn link_traits(index: &Index, items: &mut [Item<'_>]) {
    let types: BTreeMap<_, _> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item.def.kind, 10 | 11 | 23))
        .map(|(i, item)| (item.qualified.clone(), i))
        .collect();
    for path in &index.owned {
        let doc = &index.files[path];
        for (name, pos) in &doc.implementations {
            let owner = qualify(&doc.namespace, name);
            let Some(&ty) = types.get(&owner) else {
                continue;
            };
            let Some(Key::Item(ns, name)) = doc.key(*pos) else {
                continue;
            };
            let contract = qualify(&ns, &name);
            let Some(&parent) = types.get(&contract) else {
                continue;
            };
            items[ty].links.implements.insert(contract);
            items[parent].links.implemented_by.insert(owner);
        }
    }
    for i in 0..items.len() {
        if items[i].def.kind != 11 {
            continue;
        }
        for (ns, name) in items[i].doc.parents(items[i].def).0 {
            let contract = qualify(&ns, &name);
            let Some(&parent) = types.get(&contract) else {
                continue;
            };
            let child = items[i].qualified.clone();
            items[i].links.supertraits.insert(contract);
            items[parent].links.required_by.insert(child);
        }
    }
}

pub(super) type Modules = BTreeMap<String, String>;

fn modules(items: &[Item<'_>]) -> Modules {
    let mut seen = BTreeSet::new();
    let mut summaries = Modules::new();
    for item in items {
        let doc = item.doc;
        if !doc.namespace.is_empty() && seen.insert(&doc.uri) {
            let summary = summaries.entry(doc.namespace.clone()).or_default();
            if let Some(module) = doc
                .definitions
                .iter()
                .find(|d| d.kind == 2 && !d.docs.is_empty())
            {
                if !summary.is_empty() {
                    summary.push_str("\n\n");
                }
                summary.push_str(&module.docs);
            }
        }
    }
    summaries
}

fn json(name: &str, private: bool, items: &[Item<'_>], modules: &Modules) -> String {
    let descriptions = modules
        .iter()
        .map(|(ns, docs)| format!("{}:{}", quote(ns), quote(docs)))
        .collect::<Vec<_>>()
        .join(",");
    let rows = items.iter().map(|i| {
        let def = i.def;
        let params = def.params.iter().map(|p| quote(p)).collect::<Vec<_>>().join(",");
        let mut links = String::new();
        for (label, names) in [
            ("implements", &i.links.implements),
            ("implemented_by", &i.links.implemented_by),
            ("supertraits", &i.links.supertraits),
            ("required_by", &i.links.required_by),
        ] {
            if !names.is_empty() {
                let values = names.iter().map(|name| quote(name)).collect::<Vec<_>>().join(",");
                links.push_str(&format!(r#","{label}":[{values}]"#));
            }
        }
        format!(concat!(
            r#"{{"name":{},"qualified":{},"id":{},"kind":{},"module":{},"owner":{},"trait":{},"public":{},"#,
            r#""file":{},"line":{},"signature":{},"params":[{}],"docs":{}{}}}"#
        ), quote(&def.name), quote(&i.qualified), quote(&i.id), quote(i.kind),
            quote(&i.doc.namespace), quote(&i.owner), quote(&i.contract), i.public,
            quote(&i.file), i.line, quote(&def.detail), params, quote(&def.docs), links)
    }).collect::<Vec<_>>().join(",");
    format!(
        "{JSON}\"project\":{},\"private\":{private},\"modules\":{{{descriptions}}},\"items\":[{rows}]}}\n",
        quote(name)
    )
}

// Replace only a previous generated page of the same format. For a first
// write, publish the fully staged file without clobbering an existing path.
fn save(output: &Path, text: &str, marker: &str, check: bool) -> Result<()> {
    let err = |e| format!("{}: {e}", output.display());
    match output.symlink_metadata() {
        Ok(meta) => {
            let old = if meta.is_file() {
                fs::read_to_string(output)
                    .ok()
                    .filter(|s| s.starts_with(marker))
            } else {
                None
            }
            .ok_or_else(|| {
                format!(
                    "{} is not a RustV project reference of this format",
                    output.display()
                )
            })?;
            if old == text {
                return Ok(());
            }
            if check {
                return Err(format!("{} is out of date", output.display()));
            }
            format::save(output, &old, text)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if check {
                return Err(format!("missing project reference at {}", output.display()));
            }
            let parent = output
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let work = launch::Work::new(parent)?;
            let tmp = work.0.join("reference");
            fs::write(&tmp, text)
                .and_then(|_| fs::hard_link(&tmp, output))
                .map_err(err)
        }
        Err(e) => Err(err(e)),
    }
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let mut paths = vec![];
    let mut out = None;
    let (mut private, mut data, mut stdout, mut check) = (false, false, false, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--private") => private = true,
            Some("--json") => data = true,
            Some("--check") => check = true,
            Some("--stdout") => stdout = true,
            Some("-o" | "--output") if out.is_none() => {
                out = Some(PathBuf::from(args.next().ok_or(USAGE)?))
            }
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some(flag) if flag.starts_with('-') && flag != "--locked" => return Err(USAGE.into()),
            _ => paths.push(arg.clone()),
        }
    }
    if stdout && (out.is_some() || check) || data && check && out.is_none() {
        return Err(USAGE.into());
    }
    let manifest = workspace::resolve(&paths)?;
    let (root, name, project) = if let Some(p) = &manifest {
        let root = std::path::absolute(&p.root).map_err(|e| e.to_string())?;
        (
            root,
            p.name.clone(),
            Project::from_files(p.files.clone(), p.owned)?,
        )
    } else {
        let project = Project::load(&paths, false)?;
        let file = &project.index.paths[0];
        let root = file.parent().ok_or("missing source directory")?.to_owned();
        let name = file
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or("expected a UTF-8 project name")?;
        (root, name.to_owned(), project)
    };
    project.analyze()?;
    let items = items(&project.index, &root, private)?;
    let summaries = modules(&items);
    let content = if data {
        json(&name, private, &items, &summaries)
    } else {
        reference::html(&name, private, &items, &summaries)
    };
    if stdout || data && out.is_none() {
        print!("{content}");
        return Ok(());
    }
    let path = match out {
        Some(path) => path,
        None => workspace::artifact_dir(&root, "doc", !check)?.join("index.html"),
    };
    if let Some(p) = &manifest {
        p.protect(&path)?;
    }
    for file in &project.index.paths {
        check_output(file, &path)?;
    }
    save(&path, &content, if data { JSON } else { HEADER }, check)?;
    println!("{}", path.display());
    Ok(())
}
