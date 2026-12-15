// SPDX-License-Identifier: GPL-3.0-only
//! Render exactly the local dependency edges visited by source resolution.
use super::super::{json::quote, lockfile::relative, watch::take};
use super::{canonical, resolve, Group, Project, Result};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const USAGE: &str =
    "usage: rustv tree [--json] [--locked] [--workspace [--package NAME]] [PROJECT]";

struct Tree<'a> {
    base: &'a Path,
    project: &'a Project,
    seen: BTreeSet<PathBuf>,
    rows: Vec<String>,
    json: bool,
}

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

pub(crate) fn run(args: &[OsString]) -> Result<()> {
    let mut args = args.to_vec();
    let json = take(&mut args, "--json");
    let (base, projects) = if Group::requested(&args) {
        let group = Group::load(&args)?;
        (group.root, group.projects)
    } else {
        if args
            .iter()
            .any(|a| a != "--locked" && a.as_encoded_bytes().starts_with(b"-"))
        {
            return Err(USAGE.into());
        }
        let project = resolve(&args)?.ok_or(USAGE)?;
        (canonical(&project.root)?, vec![project])
    };
    let mut entries = vec![];
    for project in &projects {
        entries.push(
            Tree {
                base: &base,
                project,
                seen: BTreeSet::new(),
                rows: vec![],
                json,
            }
            .render()?,
        );
    }
    if json {
        println!(r#"{{"packages":[{}]}}"#, entries.join(","));
    } else {
        println!("{}", entries.join("\n"));
    }
    Ok(())
}
