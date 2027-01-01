// SPDX-License-Identifier: GPL-3.0-only
//! Read the same selected sources, signatures and visibility as the editor.
//! The reference contains only project-owned declarations and relative paths.
#[cfg(rv_scanner)]
use super::super::scanner;
#[cfg(not(rv_scanner))]
use super::protocol::quote;
use super::{
    super::{check_output, format, launch},
    index::{Definition, Document, Index, Key},
    project::Project,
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
    #[cfg(rv_scanner)]
    pub kind: String,
    #[cfg(not(rv_scanner))]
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

#[cfg(rv_scanner)]
fn qualify(ns: &str, word: &str) -> String {
    scanner::rv_editor_qualified(ns.to_owned(), word.to_owned())
}

#[cfg(not(rv_scanner))]
pub(super) fn qualify(ns: &str, word: &str) -> String {
    if ns.is_empty() {
        word.to_owned()
    } else {
        format!("{ns}.{word}")
    }
}

#[cfg(rv_scanner)]
fn owner(index: &Index, doc: &Document, def: &Definition) -> Option<(String, bool)> {
    scanner::rv_reference_owner(
        def.key.clone(),
        || index.public(doc, def),
        |key| index.find(&key).map(|(_, parent)| parent.public),
    )
}

#[cfg(not(rv_scanner))]
fn owner(index: &Index, doc: &Document, def: &Definition) -> Option<(String, bool)> {
    let (ns, ty) = match &def.key {
        Key::v_Item(..) => return Some((String::new(), index.public(doc, def))),
        Key::v_Method(ns, ty, _) | Key::v_Variant(ns, ty, _) | Key::v_Field(ns, ty, _) => (ns, ty),
        _ => return None,
    };
    let record = ty.split("::").next()?;
    let (_, item) = index.find(&Key::v_Item(ns.clone(), record.into()))?;
    Some((qualify(ns, ty), item.public && index.public(doc, def)))
}

#[cfg(rv_scanner)]
fn items<'a>(index: &'a Index, root: &Path, private: bool) -> Result<Vec<Item<'a>>> {
    let sources = index.owned.iter().map(|path| (path, &index.files[path])).collect::<Vec<_>>();
    let rows = scanner::rv_reference_index(
        private,
        sources.len() as u64,
        |i| {
            let (path, doc) = sources[i as usize];
            let relative = path.strip_prefix(root).ok()
                .or_else(|| path.file_name().map(Path::new))
                .and_then(Path::to_str)
                .ok_or("expected a UTF-8 source filename")?;
            let file = if cfg!(windows) { relative.replace('\\', "/") } else { relative.to_owned() };
            Ok((doc.namespace.clone(), file, doc.definitions.len() as u64))
        },
        |i, j| {
            let doc = sources[i as usize].1;
            let def = &doc.definitions[j as usize];
            (def.kind as u64, def.name.clone(), def.kind == 6 && doc.associated(def))
        },
        |i, j| {
            let doc = sources[i as usize].1;
            owner(index, doc, &doc.definitions[j as usize])
        },
    )?;
    let mut result = Vec::with_capacity(rows.as_slice().len());
    for row in rows.into_vec() {
        let doc = sources[row.p_document as usize].1;
        let def = &doc.definitions[row.p_definition as usize];
        let contract = match doc.contracts.get(&def.index).and_then(|&pos| index.resolve(doc, pos)) {
            Some(Key::v_Item(ns, ty)) => qualify(&ns, &ty),
            _ => String::new(),
        };
        result.push(Item {
            doc,
            def,
            kind: row.p_kind,
            qualified: row.p_qualified,
            id: row.p_id,
            owner: row.p_owner,
            contract,
            links: TraitLinks::default(),
            public: row.p_visible,
            file: row.p_file,
            line: doc.lines.human(&doc.text, doc.offset(def.index)).0,
        });
    }
    link_traits(index, &mut result);
    Ok(result)
}

#[cfg(not(rv_scanner))]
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
                Some(Key::v_Item(ns, ty)) => qualify(&ns, &ty),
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
#[cfg(rv_scanner)]
fn link_traits(index: &Index, items: &mut [Item<'_>]) {
    let mut implementations = Vec::new();
    for path in &index.owned {
        let doc = &index.files[path];
        for (name, pos) in &doc.implementations {
            if let Some(Key::v_Item(ns, ty)) = doc.key(*pos) {
                implementations.push((qualify(&doc.namespace, name), qualify(&ns, &ty)));
            }
        }
    }
    let symbols = items.iter().map(|i| (i.def.kind as u64, i.qualified.clone())).collect();
    let edges = scanner::rv_reference_edges(
        scanner::RvList::new(symbols),
        scanner::RvList::new(implementations),
        |i| {
            let item = &items[i as usize];
            scanner::RvList::new(item.doc.parents(item.def).0.into_iter()
                .map(|(ns, name)| qualify(&ns, &name)).collect())
        },
    );
    for (i, j, inherited) in edges.into_vec() {
        let (i, j) = (i as usize, j as usize);
        let child = items[i].qualified.clone();
        let parent = items[j].qualified.clone();
        if inherited {
            items[i].links.supertraits.insert(parent);
            items[j].links.required_by.insert(child);
        } else {
            items[i].links.implements.insert(parent);
            items[j].links.implemented_by.insert(child);
        }
    }
}

#[cfg(not(rv_scanner))]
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
            let Some(Key::v_Item(ns, name)) = doc.key(*pos) else {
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

#[cfg(rv_scanner)]
fn modules(items: &[Item<'_>]) -> Modules {
    scanner::rv_reference_modules(
        items.len() as u64,
        |i| {
            let doc = items[i as usize].doc;
            (doc.namespace.clone(), doc.uri.clone())
        },
        |i| items[i as usize].doc.definitions.iter()
            .find(|d| d.kind == 2 && !d.docs.is_empty())
            .map(|d| d.docs.clone())
            .unwrap_or_default(),
    ).into_vec().into_iter().collect()
}

#[cfg(not(rv_scanner))]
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

#[cfg(rv_scanner)]
fn json(name: &str, private: bool, items: &[Item<'_>], modules: &Modules) -> String {
    scanner::rv_reference_json(
        JSON.to_owned(),
        name.to_owned(),
        private,
        reference::rows(items),
        scanner::RvList::new(modules.iter().map(|(ns, docs)| (ns.clone(), docs.clone())).collect()),
        |i| {
            let item = &items[i as usize];
            let required = item.def.kind == 6 && item.doc.word(item.def.limit) == ";";
            (scanner::RvList::new(item.def.params.clone()), required)
        },
        |i, alias| reference::local(&items[i as usize], &alias),
        |i, kind| reference::related(&items[i as usize], kind),
    )
}

#[cfg(not(rv_scanner))]
fn json(name: &str, private: bool, items: &[Item<'_>], modules: &Modules) -> String {
    let descriptions = modules
        .iter()
        .map(|(ns, docs)| format!("{}:{}", quote(ns), quote(docs)))
        .collect::<Vec<_>>()
        .join(",");
    let traits: BTreeSet<_> = items.iter()
        .filter(|i| i.kind == "trait")
        .map(|i| i.qualified.as_str())
        .collect();
    let rows = items.iter().map(|i| {
        let def = i.def;
        let params = def.params.iter().map(|p| quote(p)).collect::<Vec<_>>().join(",");
        let mut links = String::new();
        if matches!(i.kind, "method" | "associated function") && traits.contains(i.owner.as_str()) {
            // Signature text deliberately omits method bodies. Library
            // comparisons need to know when an implementor must supply one.
            let required = i.doc.word(def.limit) == ";";
            links.push_str(&format!(r#","required":{required}"#));
        }
        let imported = i.doc.imports.iter().filter_map(|(alias, (local, target))| {
            (*local && def.detail.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
                .any(|w| w.split_once('.').is_some_and(|(a, _)| a == alias)))
                .then(|| format!("{}:{}", quote(alias), quote(target)))
        }).collect::<Vec<_>>().join(",");
        if !imported.is_empty() {
            links.push_str(&format!(r#","imports":{{{imported}}}"#));
        }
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
#[cfg(rv_scanner)]
fn save(output: &Path, text: &str, marker: &str, check: bool) -> Result<()> {
    use scanner::rv_ReferenceWrite::*;
    let metadata = match output.symlink_metadata() {
        Ok(meta) => Some(meta),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", output.display())),
    };
    let old = metadata.as_ref().filter(|m| m.is_file()).and_then(|_| fs::read_to_string(output).ok());
    let plan = scanner::rv_reference_write(
        output.display().to_string(), check, metadata.is_some(),
        old.as_ref().is_some_and(|s| s.starts_with(marker)), old.as_deref() == Some(text),
    )?;
    match plan {
        v_Current => Ok(()),
        v_Create => create(output, text),
        v_Replace => format::save(output, old.as_deref().unwrap(), text),
    }
}

// Publish an already staged file without replacing an intervening writer.
fn create(output: &Path, text: &str) -> Result<()> {
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let work = launch::Work::new(parent)?;
    let tmp = work.0.join("reference");
    fs::write(&tmp, text)
        .and_then(|_| fs::hard_link(&tmp, output))
        .map_err(|e| format!("{}: {e}", output.display()))
}

#[cfg(not(rv_scanner))]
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
            create(output, text)
        }
        Err(e) => Err(err(e)),
    }
}

fn load(paths: &[OsString]) -> Result<(PathBuf, String, Project, Option<workspace::Project>)> {
    let manifest = workspace::resolve(paths)?;
    let (root, name, project) = if let Some(p) = &manifest {
        let root = std::path::absolute(&p.root).map_err(|e| e.to_string())?;
        (
            root,
            p.name.clone(),
            Project::from_files(p.files.clone(), p.owned, p.packages.clone())?,
        )
    } else {
        let project = Project::load(paths, false)?;
        let file = &project.index.paths[0];
        let root = file.parent().ok_or("missing source directory")?.to_owned();
        let name = file
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or("expected a UTF-8 project name")?;
        (root, name.to_owned(), project)
    };
    project.analyze()?;
    Ok((root, name, project, manifest))
}

pub(super) fn snapshot(paths: &[OsString]) -> Result<String> {
    let (root, name, project, _) = load(paths)?;
    let items = items(&project.index, &root, false)?;
    Ok(json(&name, false, &items, &modules(&items)))
}

struct Options {
    paths: Vec<OsString>,
    out: Option<PathBuf>,
    private: bool,
    data: bool,
    stdout: bool,
    check: bool,
}

// Flag recognition only needs valid UTF-8. Keep native paths for loading,
// protection checks and publication, including any non-Unicode names.
#[cfg(rv_scanner)]
fn options(args: &[OsString]) -> Result<Option<Options>> {
    let words = args.iter().map(|s| s.to_str().unwrap_or_default().to_owned()).collect();
    Ok(scanner::rv_reference_request(scanner::RvList::new(words)).map_err(|_| USAGE)?.map(|plan| Options {
        paths: plan.p_paths.as_slice().iter().map(|&i| args[i as usize].clone()).collect(),
        out: plan.p_output.map(|i| PathBuf::from(&args[i as usize])),
        private: plan.p_private,
        data: plan.p_json,
        stdout: plan.p_stdout,
        check: plan.p_check,
    }))
}

#[cfg(not(rv_scanner))]
fn options(args: &[OsString]) -> Result<Option<Options>> {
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
            Some("--help" | "-h") => return Ok(None),
            Some(flag) if flag.starts_with('-') && flag != "--locked" => return Err(USAGE.into()),
            _ => paths.push(arg.clone()),
        }
    }
    if stdout && (out.is_some() || check) || data && check && out.is_none() {
        return Err(USAGE.into());
    }
    let stdout = stdout || data && out.is_none();
    Ok(Some(Options { paths, out, private, data, stdout, check }))
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let Some(Options { paths, out, private, data, stdout, check }) = options(args)? else {
        println!("{USAGE}");
        return Ok(());
    };
    let (root, name, project, manifest) = load(&paths)?;
    let items = items(&project.index, &root, private)?;
    let summaries = modules(&items);
    let content = if data {
        json(&name, private, &items, &summaries)
    } else {
        reference::html(&name, private, &items, &summaries)
    };
    if stdout {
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
