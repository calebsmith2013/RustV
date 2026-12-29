// SPDX-License-Identifier: GPL-3.0-only
//! Source warnings shared by the CLI and editor. Treat an uncertain use as a
//! read. Never delete an initializer to silence an unused-binding warning.
use super::{
    fixes::{self, Edit},
    index::{Document, Index},
    project::Project,
    protocol::quote,
    Result,
};
#[cfg(not(rv_scanner))]
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

const LINT: &str = "usage: rustv lint [--json] [--deny-warnings] [PROJECT | SOURCE...]";
const FIX: &str = "usage: rustv fix [--check | --dry-run] [PROJECT | SOURCE...]";

#[cfg(rv_scanner)]
use super::super::scanner::{self, RvList};

// Independent seed for compiler/lints.rv. Closing an inner block cannot
// finish the return statement in the block that contains it.
#[cfg(not(rv_scanner))]
fn flow_warnings(words: &[String]) -> Vec<(usize, u8)> {
    let mut issues = vec![];
    let mut exits = vec![];
    let mut depth = 0usize;
    let at = |i| words.get(i).map(String::as_str).unwrap_or("");
    for (i, word) in words.iter().enumerate() {
        let start = i == 0 || matches!(at(i - 1), "{" | "}" | ";");
        match word.as_str() {
            "return" | "break" | "continue" if start => exits.push(depth),
            "{" | "[" | "(" => depth += 1,
            "}" | "]" | ")" => {
                if exits.last() == Some(&depth) {
                    exits.pop();
                }
                depth = depth.saturating_sub(1);
            }
            ";" if exits.last() == Some(&depth) => {
                exits.pop();
                if !matches!(at(i + 1), "" | "}" | ";") {
                    issues.push((i + 1, 1));
                }
            }
            "if" | "while" => {
                if at(i + 2) == "{" && (at(i + 1) == "false" || word == "if" && at(i + 1) == "true")
                {
                    issues.push((i + 1, 3));
                }
                if at(i + 4) == "{" {
                    match (at(i + 2), at(i + 3)) {
                        ("==" | "!=", "true" | "false") => issues.push((i + 1, 4)),
                        ("&&" | "||", rhs) if rhs == at(i + 1) => issues.push((i + 1, 5)),
                        _ => (),
                    }
                }
            }
            _ => (),
        }
        if start && at(i + 1) == "=" && at(i + 2) == word && at(i + 3) == ";" {
            issues.push((i, 2));
        }
    }
    issues
}

pub(super) struct Warning {
    pub pos: usize,
    pub code: String,
    pub message: String,
    pub edit: Option<Edit>,
}

impl Warning {
    #[cfg(not(rv_scanner))]
    fn new(pos: usize, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            pos,
            code: code.into(),
            message: message.into(),
            edit: None,
        }
    }

    #[cfg(not(rv_scanner))]
    fn with(mut self, edit: Edit) -> Self {
        self.edit = Some(edit);
        self
    }

    fn render(&self, path: &Path, doc: &Document, json: bool) -> String {
        let (line, column) = doc.lines.human(&doc.text, doc.offset(self.pos));
        if json {
            format!(
                r#"{{"path":{},"line":{line},"column":{column},"code":{},"message":{},"fixable":{}}}"#,
                quote(&path.to_string_lossy()),
                quote(&self.code),
                quote(&self.message),
                self.edit.is_some()
            )
        } else {
            let help = if self.edit.is_some() {
                " (rustv fix)"
            } else {
                ""
            };
            format!(
                "{}:{line}:{column}: warning[{}]: {}{help}",
                path.display(),
                self.code,
                self.message
            )
        }
    }
}

#[cfg(not(rv_scanner))]
fn flow(doc: &Document, warnings: &mut Vec<Warning>) {
    for (i, issue) in flow_warnings(&doc.names) {
        let name = doc.word(i);
        let binding = doc.binding_at(name, i).is_some();
        let warning = match issue {
            1 => Warning::new(i, "unreachable", "statement after an unconditional exit"),
            2 if binding => Warning::new(
                i,
                "self-assignment",
                format!("assignment leaves {name} unchanged"),
            ),
            3 => Warning::new(
                i,
                "constant-condition",
                format!("condition is always {name}"),
            ),
            4 | 5 if binding => {
                let positive =
                    issue == 5 || (doc.word(i + 1) == "==") == (doc.word(i + 2) == "true");
                let replacement = if positive {
                    name.to_owned()
                } else {
                    format!("!{name}")
                };
                let code = if issue == 5 {
                    "repeated-condition"
                } else {
                    "boolean-comparison"
                };
                let mut finding = Warning::new(
                    i,
                    code,
                    format!("condition can be written as `{replacement}`"),
                );
                if (i..i + 2).all(|p| doc.gap(p).is_some_and(|s| s.trim().is_empty())) {
                    finding.edit = Some(Edit::new(doc.offset(i)..doc.end(i + 2), replacement));
                }
                finding
            }
            _ => continue,
        };
        warnings.push(warning);
    }
}

#[cfg(not(rv_scanner))]
fn unused_import(doc: &Document, start: usize) -> Option<Warning> {
    if !matches!(doc.word(start + 1), "std" | "local") {
        return None;
    }
    let name = doc.word(start + 2);
    let alias = if doc.word(start + 3) == "as" {
        start + 4
    } else {
        start + 2
    };
    let end = alias + 1;
    // std iter changes loop lowering even without a qualified call.
    if doc.word(end) != ";"
        || matches!(name, "native" | "iter")
        || doc.names[end + 1..]
            .iter()
            .any(|s| s == name || s == doc.word(alias))
    {
        return None;
    }
    let mut warning = Warning::new(
        alias,
        "unused-import",
        format!("unused import {}", doc.word(alias)),
    );
    if (start..end).all(|i| doc.gap(i).is_some_and(|s| s.trim().is_empty())) {
        let from = doc.offset(start);
        let mut to = doc.end(end);
        if from == 0 || doc.text[..from].ends_with('\n') {
            let rest = &doc.text[to..];
            if rest.starts_with("\r\n") {
                to += 2;
            } else if rest.starts_with('\n') {
                to += 1;
            }
        }
        warning.edit = Some(Edit::new(from..to, ""));
    }
    Some(warning)
}

#[cfg(not(rv_scanner))]
fn possible_write(doc: &Document, i: usize) -> bool {
    matches!(
        doc.word(i + 1),
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "[" | "."
    ) || super::super::parser::bit_assignment(&doc.names[i + 1..]).is_some()
        || i >= 2 && doc.word(i - 1) == "(" && super::super::parser::mutates_argument(doc.word(i - 2))
}

#[cfg(not(rv_scanner))]
pub(super) fn warnings(index: &Index, doc: &Document, discarded: &[usize]) -> Vec<Warning> {
    let mut issues = Vec::new();
    let mut uses = BTreeMap::<&str, Vec<usize>>::new();
    for (i, name) in doc.names.iter().enumerate() {
        uses.entry(name).or_default().push(i);
        if name == "use" {
            issues.extend(unused_import(doc, i));
        }
    }
    flow(doc, &mut issues);
    for def in &doc.definitions {
        if def.name.starts_with('_') {
            continue;
        }
        let i = def.index;
        let name = &def.name;
        if def.kind == 12
            && !def.public
            && !name.starts_with("test_")
            && !name.starts_with("bench_")
            && !index.files.values().any(|file| {
                file.namespace == doc.namespace
                    && file
                        .names
                        .iter()
                        .enumerate()
                        .any(|(j, n)| n == name && (file.uri != doc.uri || j != i))
            })
        {
            issues.push(Warning::new(
                i,
                "unused-function",
                format!("unused private function {name}"),
            ));
        }
        if def.kind != 13
            || i == 0
            || doc.word(i - 1) != "let"
                && !(i >= 2 && doc.word(i - 2) == "let" && doc.word(i - 1) == "mut")
        {
            continue;
        }
        let occurrences = &uses[name.as_str()];
        let first = occurrences.partition_point(|&j| j <= i);
        let end = occurrences.partition_point(|&j| j <= def.limit);
        let Some(references) = occurrences.get(first..end) else {
            continue;
        };
        if references.is_empty() {
            let mut replacement = format!("_{name}");
            while uses.contains_key(replacement.as_str()) {
                replacement.insert(0, '_');
            }
            issues.push(
                Warning::new(i, "unused-binding", format!("unused binding {name}"))
                    .with(Edit::new(doc.offset(i)..doc.end(i), replacement)),
            );
        }
        if doc.word(i - 1) == "mut" && !references.iter().any(|&j| possible_write(doc, j)) {
            let to = if doc.gap(i - 1).is_some_and(|s| s.trim().is_empty()) {
                doc.offset(i)
            } else {
                doc.end(i - 1)
            };
            issues.push(
                Warning::new(i - 1, "unused-mut", format!("{name} is never mutated"))
                    .with(Edit::new(doc.offset(i - 1)..to, "")),
            );
        }
    }
    for &offset in discarded {
        if let Some(pos) = doc.token(offset) {
            // Intention matters. Applying an automatic fix here would
            // convert an overlooked failure into a deliberate discard.
            issues.push(Warning::new(pos, "unused-result",
                "discarded result. Handle the failure, propagate it with `?` or explicitly write `let _ = ...;`"));
        }
    }
    issues.sort_by_key(|issue| issue.pos);
    issues
}

#[cfg(rv_scanner)]
pub(super) fn warnings(index: &Index, doc: &Document, discarded: &[usize]) -> Vec<Warning> {
    let definitions = doc.definitions.iter().map(|def| scanner::rv_LintDefinition {
        p_index: def.index as u64,
        p_limit: def.limit as u64,
        p_kind: def.kind as u64,
        p_exported: def.public,
        p_name: def.name.clone(),
    }).collect();
    let warnings = scanner::rv_source_lints(
        RvList::new(doc.names.clone()),
        RvList::new(definitions),
        |i| doc.binding_at(doc.word(i as usize), i as usize).is_some(),
        |name, i| index.files.values().any(|file| {
            file.namespace == doc.namespace && file.names.iter().enumerate().any(|(j, n)| {
                *n == name && (file.uri != doc.uri || j != i as usize)
            })
        }),
        |i| scanner::rv_LintSpan {
            p_first: doc.offset(i as usize) as u64,
            p_end: doc.end(i as usize) as u64,
            p_plain: doc.gap(i as usize).is_some_and(|s| s.trim().is_empty()),
        },
        |at| doc.text.as_bytes().get(at as usize).map_or(256, |&b| b as u64),
    );
    let tokens = discarded.iter().filter_map(|&offset| doc.token(offset).map(|i| i as u64)).collect();
    scanner::rv_lint_results(warnings, RvList::new(tokens)).into_vec().into_iter().map(|issue| Warning {
        pos: issue.p_pos as usize,
        code: issue.p_code,
        message: issue.p_message,
        edit: issue.p_edit.map(|edit| Edit::new(
            edit.p_first as usize..edit.p_end as usize, edit.p_replacement,
        )),
    }).collect()
}

pub(super) fn run(args: &[OsString], fix: bool) -> Result<()> {
    let usage = if fix { FIX } else { LINT };
    let (mut json, mut deny, mut check, mut dry) = (false, false, false, false);
    let mut paths = vec![];
    for arg in args {
        match arg.to_str() {
            Some("--help" | "-h") => {
                println!("{usage}");
                return Ok(());
            }
            Some("--json") if !fix => json = true,
            Some("--deny-warnings") if !fix => deny = true,
            Some("--dry-run") if fix && !check => dry = true,
            Some("--check") if fix && !dry => check = true,
            Some(s) if s.starts_with('-') && s != "--locked" => return Err(usage.into()),
            _ => paths.push(arg.clone()),
        }
    }
    let project = Project::load(&paths, true)?;
    if fix {
        return fixes::run(project, check, dry);
    }
    let discarded = project.analyze_results(true)?;
    let mut messages = vec![];
    for path in &project.index.owned {
        let doc = &project.index.files[path];
        let offsets = discarded.get(path).map(Vec::as_slice).unwrap_or_default();
        let issues = warnings(&project.index, doc, offsets);
        messages.extend(
            issues.iter()
                .map(|issue| issue.render(path, doc, json)),
        );
    }
    if json {
        println!("[{}]", messages.join(","));
    } else {
        for message in &messages {
            println!("{message}");
        }
        println!("{} warning(s)", messages.len());
    }
    if deny && !messages.is_empty() {
        return Err("lint warnings denied".into());
    }
    Ok(())
}
