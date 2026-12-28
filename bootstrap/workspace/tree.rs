// SPDX-License-Identifier: GPL-3.0-only
//! Render exactly the local dependency edges visited by source resolution.
use super::super::{json::quote, lockfile::relative};
#[cfg(rv_scanner)]
use super::super::{launch, scanner};
#[cfg(not(rv_scanner))]
use super::super::watch::take;
use super::{canonical, resolve, Group, Project, Result};
#[cfg(not(rv_scanner))]
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;
#[cfg(not(rv_scanner))]
use std::path::PathBuf;

const USAGE: &str =
    "usage: rustv tree [--json] [--locked] [--workspace [--package NAME]] [PROJECT]";

#[cfg(not(rv_scanner))]
struct Tree<'a> {
    base: &'a Path,
    project: &'a Project,
    seen: BTreeSet<PathBuf>,
    rows: Vec<String>,
    json: bool,
}

#[cfg(not(rv_scanner))]
impl Tree<'_> {
    fn path(&self, path: &Path) -> Result<String> {
        if path == self.base {
            Ok(".".into())
        } else {
            relative(self.base, path)
        }
    }

    fn visit(&mut self, source: &Path, depth: usize) -> Result<()> {
        let Some(edges) = self.project.edges.get(source) else {
            return Ok(());
        };
        for (name, target) in edges {
            let path = self.path(target)?;
            let first = self.seen.insert(target.clone());
            self.rows.push(if self.json {
                format!(
                    r#"{{"from":{},"alias":{},"path":{}}}"#,
                    quote(&self.path(source)?),
                    quote(name),
                    quote(&path)
                )
            } else {
                format!(
                    "{}{} ({path}){}",
                    "  ".repeat(depth),
                    name,
                    if first { "" } else { " (*)" }
                )
            });
            if first {
                self.visit(target, depth + 1)?;
            }
        }
        Ok(())
    }

    fn render(mut self) -> Result<String> {
        let root = canonical(&self.project.root)?;
        let path = self.path(&root)?;
        let name = &self.project.name;
        if !self.json {
            self.rows.push(format!("{name} ({path})"));
        }
        self.visit(&root, 1)?;
        if self.json {
            Ok(format!(
                r#"{{"name":{},"path":{},"edges":[{}]}}"#,
                quote(name),
                quote(&path),
                self.rows.join(",")
            ))
        } else {
            Ok(self.rows.join("\n"))
        }
    }
}

// The sorted maps have one canonical unit per target. Reserve index
// zero for the selected root and format a path only when first needed.
#[cfg(rv_scanner)]
fn render(base: &Path, project: &Project, json: bool) -> Result<String> {
    use scanner::RvList;
    let root = canonical(&project.root)?;
    let paths: Vec<_> = std::iter::once(&root)
        .chain(project.units.keys().filter(|p| **p != root))
        .collect();
    let ids: std::collections::BTreeMap<_, _> = paths.iter().enumerate()
        .map(|(i, p)| (*p, i as u64)).collect();
    scanner::rv_project_tree(
        project.name.clone(), json,
        |i| {
            let path = paths[i as usize].as_path();
            if path == base { Ok(".".into()) } else { relative(base, path) }
        },
        |i| RvList::new(project.edges.get(paths[i as usize]).into_iter().flatten()
            .map(|(name, target)| (name.clone(), ids[target])).collect()),
        |text| quote(&text),
    )
}

#[cfg(not(rv_scanner))]
fn render(base: &Path, project: &Project, json: bool) -> Result<String> {
    Tree { base, project, seen: BTreeSet::new(), rows: vec![], json }.render()
}

#[cfg(rv_scanner)]
fn options(args: &[OsString]) -> Result<(bool, bool, Vec<OsString>)> {
    let (workspace, json, inputs) = scanner::rv_tree_options(launch::option_words(args))?;
    Ok((workspace, json, inputs.into_vec().into_iter().map(|i| args[i as usize].clone()).collect()))
}

#[cfg(not(rv_scanner))]
fn options(args: &[OsString]) -> Result<(bool, bool, Vec<OsString>)> {
    let mut args = args.to_vec();
    let json = take(&mut args, "--json");
    let workspace = Group::requested(&args);
    if !workspace && args.iter().any(|a| a != "--locked" && a.as_encoded_bytes().starts_with(b"-")) {
        return Err(USAGE.into());
    }
    Ok((workspace, json, args))
}

pub(crate) fn run(args: &[OsString]) -> Result<()> {
    let (workspace, json, args) = options(args)?;
    let (base, projects) = if workspace {
        let group = Group::load(&args)?;
        (group.root, group.projects)
    } else {
        let project = resolve(&args)?.ok_or(USAGE)?;
        (canonical(&project.root)?, vec![project])
    };
    let entries = projects.iter()
        .map(|project| render(&base, project, json))
        .collect::<Result<Vec<_>>>()?;
    #[cfg(rv_scanner)]
    println!("{}", scanner::rv_tree_output(scanner::RvList::new(entries), json));
    #[cfg(not(rv_scanner))]
    if json {
        println!(r#"{{"packages":[{}]}}"#, entries.join(","));
    } else {
        println!("{}", entries.join("\n"));
    }
    Ok(())
}
