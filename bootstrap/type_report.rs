// SPDX-License-Identifier: GPL-3.0-only
//! Local types for the CLI and editor. Keep inference on the same path as
//! standalone source checks and only report complete, successful snapshots.
use super::{compile_sources, frontend, json::quote, watch, workspace, Result};
use std::ffi::OsString;
#[cfg(not(rv_scanner))]
use std::fmt::Write as _;

const USAGE: &str = "usage: rustv types [--json] [--locked] [PROJECT | SOURCE...]";

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let mut args = args.to_vec();
    let json = watch::take(&mut args, "--json");
    if args
        .iter()
        .any(|a| a != "--locked" && a.as_encoded_bytes().starts_with(b"-"))
    {
        return Err(USAGE.into());
    }
    let project = workspace::expand(&mut args, None)?;
    let packages = project.as_ref().map(|p| p.packages.clone()).unwrap_or_default();
    print!("{}", inspect(&args, None, json, &packages, project.as_ref())?);
    Ok(())
}

pub(super) fn inspect(
    args: &[OsString],
    buffers: Option<&frontend::Buffers>,
    json: bool,
    ownership: &super::package_scope::Packages,
    project: Option<&workspace::Project>,
) -> Result<String> {
    let mut libraries = frontend::options(true);
    let sources = frontend::load(args, buffers, &mut libraries.assets, project)?;
    libraries.ownership = ownership.clone();
    libraries.local_types = Some(Default::default());
    compile_sources(&sources, &mut libraries)?;
    let mut types = libraries.local_types.unwrap();
    #[cfg(rv_scanner)]
    {
        use super::scanner::{rv_type_report, rv_type_rows, RvList};
        let mut files = Vec::new();
        for (path, source) in sources {
            let Some(bindings) = types.remove(path) else { continue };
            files.push(rv_type_rows(
                path.display().to_string(), json,
                RvList::new(bindings.into_iter().map(|(pos, ty)| (pos as u64, ty)).collect()),
                |i| source.as_bytes().get(i as usize).map_or(256, |&b| b as u64),
                |i, j| source[i as usize..j as usize].to_owned(), |value| quote(&value),
            ));
        }
        Ok(rv_type_report(json, RvList::new(files)))
    }
    #[cfg(not(rv_scanner))]
    {
        let mut out = String::new();
        for (path, source) in sources {
            let Some(bindings) = types.remove(path) else {
                continue;
            };
            let mut cursor = 0;
            let (mut line, mut column) = (1, 1);
            let file = path.display().to_string();
            for (start, ty) in bindings {
                // Token positions refer to the original UTF-8 source, including
                // non-ASCII prefixes and files rewritten by module resolution.
                let Some(prefix) = source.get(cursor..start) else {
                    continue;
                };
                for c in prefix.chars() {
                    if c == '\n' {
                        line += 1;
                        column = 1;
                    } else {
                        column += 1;
                    }
                }
                cursor = start;
                let count = source[start..]
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                let end = start + count;
                let name = &source[start..end];
                if name.is_empty() || name == "_" {
                    continue;
                }
                if json {
                    if !out.is_empty() {
                        out.push(',');
                    }
                    write!(out, r#"{{"path":{},"line":{line},"column":{column},"start":{start},"end":{end},"name":{},"type":{}}}"#,
                        quote(&file), quote(name), quote(&ty)).unwrap();
                } else {
                    writeln!(out, "{file}:{line}:{column}: {name}: {ty}").unwrap();
                }
            }
        }
        if json {
            Ok(format!(
                "{{\"format\":\"rustv-types-v1\",\"bindings\":[{out}]}}\n"
            ))
        } else {
            Ok(out)
        }
    }
}
