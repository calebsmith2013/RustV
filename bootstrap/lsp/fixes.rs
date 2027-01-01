// SPDX-License-Identifier: GPL-3.0-only
//! Plan all edits in memory. Recheck the combined sources and verify every
//! destination before applying any edits. Keep user code out of the driver.
#[cfg(rv_scanner)]
use super::super::scanner;
use super::{
    check, index::Document, lint, project::Project, protocol::Position, Result, Value,
    STANDARD_MODULES,
};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

pub(super) struct Edit {
    pub span: Range<usize>,
    pub text: String,
}

impl Edit {
    pub fn new(span: Range<usize>, text: impl Into<String>) -> Self {
        Self {
            span,
            text: text.into(),
        }
    }
}

// The primary location is the closing brace. The compiler attaches
// a second location only for a matching, discarded final expression.
#[cfg(rv_scanner)]
pub(super) fn semicolon(doc: &Document, i: usize, d: &Value) -> Option<(String, Edit)> {
    let previous = i.checked_sub(1)?;
    if doc.word(i) != "}" || doc.word(previous) != ";" {
        return None;
    }
    let span = doc.offset(previous)..doc.end(previous);
    let matches = scanner::rv_editor_semicolon(
        d.clone(), super::super::diagnostics::REMOVE_SEMICOLON.into(), doc.uri.clone(),
        span.start as u64, span.end as u64, usize::MAX as u64,
        |line, column| doc.lines.offset(&doc.text, Position {
            line: line as usize, character: column as usize,
        }) as u64,
    ).ok()?;
    matches.then(|| ("Remove the semicolon to return the value".into(), Edit::new(span, "")))
}

#[cfg(not(rv_scanner))]
pub(super) fn semicolon(doc: &Document, i: usize, d: &Value) -> Option<(String, Edit)> {
    let previous = i.checked_sub(1)?;
    if doc.word(i) != "}" || doc.word(previous) != ";" {
        return None;
    }
    let [note] = d.field("relatedInformation").ok()?.list().ok()? else {
        return None;
    };
    let location = note.field("location").ok()?;
    let range = location.field("range").ok()?;
    let pos = |key| {
        let value = Position::read(range.field(key).ok()?).ok()?;
        Some(doc.lines.offset(&doc.text, value))
    };
    if note.field("message").ok()?.text().ok()? != super::super::diagnostics::REMOVE_SEMICOLON
        || location.field("uri").ok()?.text().ok()? != doc.uri
        || pos("start")? != doc.offset(previous)
        || pos("end")? != doc.end(previous)
    {
        return None;
    }
    let remove = doc.offset(previous)..doc.end(previous);
    Some((
        "Remove the semicolon to return the value".into(),
        Edit::new(remove, ""),
    ))
}

// Only offer a compiler hint for the exact token named by the diagnostic.
// The same code translates hints for editor quick fixes and the native CLI.
#[cfg(rv_scanner)]
pub(super) fn suggestion(doc: &Document, i: usize, message: &str) -> Option<(String, Edit)> {
    let old = doc.word(i);
    let span = doc.offset(i)..doc.end(i);
    if doc.text.get(span.clone())? != old {
        return None;
    }
    if message.starts_with("invalid enum pattern ") {
        let (title, start, end, text) = scanner::rv_editor_variant_fix(
            doc.text.clone(), i as u64, message.to_owned(), |j| doc.word(j as usize).to_owned(),
            |j| doc.offset(j as usize) as u64, |j| doc.end(j as usize) as u64,
        )?;
        return Some((title, Edit::new(start as usize..end as usize, text)));
    }
    let (title, start, end, text) = scanner::rv_editor_suggestion(
        message.to_owned(), old.to_owned(), span.start as u64, span.end as u64,
        i.checked_sub(1).map(|j| (doc.word(j).to_owned(), doc.end(j) as u64)),
        || import(doc, old).map(|edit| (edit.span.start as u64, edit.text)),
    )?;
    Some((title, Edit::new(start as usize..end as usize, text)))
}

#[cfg(not(rv_scanner))]
pub(super) fn suggestion(doc: &Document, i: usize, message: &str) -> Option<(String, Edit)> {
    let old = doc.word(i);
    let mut lines = message.lines();
    if !lines
        .next()?
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|s| s == old)
        || doc.text.get(doc.offset(i)..doc.end(i))? != old
    {
        return None;
    }
    for line in lines {
        let line = line.strip_prefix("  = ").unwrap_or(line);
        if i > 0 && line.starts_with("insert `;` before ")
            && super::super::frontend::recovery::statement_start(old)
            && line == format!("insert `;` before `{old}`")
            && !matches!(doc.word(i - 1), ";" | "{")
        {
            let at = doc.end(i - 1);
            return Some(("Insert the missing semicolon".into(), Edit::new(at..at, ";")));
        }
        if let Some(hint) = line
            .strip_prefix("did you mean `")
            .and_then(|s| s.strip_suffix("`?"))
        {
            let name = hint.rsplit('.').next()?;
            if name == old
                || name.is_empty()
                || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                continue;
            }
            return Some((
                format!("Replace {old} with {name}"),
                Edit::new(doc.offset(i)..doc.end(i), name),
            ));
        }
        if line == format!("add `use std {old};` at the top of this file") {
            return Some((format!("Import std {old}"), import(doc, old)?));
        }
    }
    None
}

// Return the name and last token of one declared type parameter. Bounds
// can be local traits, including a module-qualified name such as tags.Rank.
#[cfg(not(rv_scanner))]
fn parameter(doc: &Document, open: usize, name: &str) -> Option<(usize, usize)> {
    if doc.word(open) != "<" {
        return None;
    }
    let mut at = open + 1;
    while at < doc.names.len() && doc.word(at) != ">" {
        let end = (at + 1..doc.names.len()).find(|&j| matches!(doc.word(j), ">" | ","))?;
        if doc.word(at) == name {
            return Some((at, end - 1));
        }
        at = end + 1;
    }
    None
}

// Only suggest source spellings that are already in scope. Do not add
// an import or expose the compiler's internal name for a local trait.
#[cfg(not(rv_scanner))]
fn trait_name(doc: &Document, needed: &str) -> Option<String> {
    use super::super::modules::ident;
    let Some((module, name)) = needed.split_once('.') else {
        return ident(needed).then(|| needed.to_owned());
    };
    if !ident(module) || !ident(name) {
        return None;
    }
    if doc.namespace == module {
        return Some(name.to_owned());
    }
    doc.imports.iter().find_map(|(alias, (local, original))| {
        (*local && original == module).then(|| format!("{alias}.{name}"))
    })
}

// Tightening a declaration changes what callers may pass. Offer it as
// an explicit editor action only. Never apply it through the CLI fixer.
#[cfg(rv_scanner)]
pub(super) fn bound(
    doc: &Document,
    symbols: &[super::super::symbols::Symbol],
    site: usize,
    message: &str,
) -> Option<(String, Edit)> {
    let (title, append, first, last, replacement) = scanner::rv_editor_bound(
        message.to_owned(), doc.namespace.clone(), doc.imports.contains_key("json"),
        site as u64, doc.names.len() as u64, |i| doc.word(i as usize).to_owned(),
        symbols.len() as u64, |i| {
            let symbol = &symbols[i as usize];
            (symbol.first as u64, symbol.owner as u64)
        },
        |name| doc.imports.iter().find_map(|(alias, (local, original))| {
            (*local && original == &name).then(|| alias.clone())
        }),
        |alias| doc.imports.get(&alias).and_then(|(local, original)| local.then(|| original.clone())),
        |a, b| doc.text.get(doc.offset(a as usize)..doc.end(b as usize)).map(str::to_owned),
    )?;
    let end = doc.end(last as usize);
    let start = if append { end } else { doc.offset(first as usize) };
    Some((title, Edit::new(start..end, replacement)))
}

#[cfg(not(rv_scanner))]
pub(super) fn bound(
    doc: &Document,
    symbols: &[super::super::symbols::Symbol],
    site: usize,
    message: &str,
) -> Option<(String, Edit)> {
    let (name, bounds) = message
        .strip_prefix("declare `")?
        .strip_suffix("` in the type parameters")?
        .split_once(": ")?;
    let mut proposed = bounds.rsplit(" + ");
    let needed = trait_name(doc, proposed.next()?)?;
    if needed == "json" && !doc.imports.contains_key("json") {
        return None;
    }
    let item = symbols.iter().rev().find(|s| s.first <= site)?;
    let open = match doc.word(item.first) {
        "fn" | "struct" | "enum" | "type" => item.first + 2,
        "impl" => item.first + 1,
        _ => return None,
    };
    let (start, end) = parameter(doc, open, name).or_else(|| {
        // A method can require a bound on the surrounding implementation.
        let owner = symbols
            .iter()
            .find(|s| s.owner == item.owner && doc.word(s.first) == "impl")?;
        parameter(doc, owner.first + 1, name)
    })?;
    let title = format!("Require {needed} for {name}");
    let after = doc.end(end);
    if start == end {
        return Some((title, Edit::new(after..after, format!(": {needed}"))));
    }
    if doc.word(start + 1) != ":" {
        return None;
    }
    let mut weaker = vec![];
    let mut kept = vec![];
    let mut at = start + 2;
    while at <= end {
        let last = if doc.word(at + 1) == "." { at + 2 } else { at };
        if last > end || (last < end && doc.word(last + 1) != "+") {
            return None;
        }
        // The compiler has already accounted for implied bounds and
        // supertraits. Compare canonical names while retaining local spelling.
        let qualifier = if last == at {
            doc.namespace.as_str()
        } else {
            let (true, module) = doc.imports.get(doc.word(at))? else { return None };
            module.as_str()
        };
        let retain = proposed.clone().any(|value| {
            let (ns, name) = value.split_once('.').unwrap_or(("", value));
            name == doc.word(last) && (ns == qualifier || (ns.is_empty() && last == at))
        });
        if !retain {
            weaker.push((at, last));
        } else {
            kept.push(doc.text.get(doc.offset(at)..doc.end(last))?);
        }
        at = last + 2;
    }
    let edit = match weaker.as_slice() {
        [] => Edit::new(after..after, format!(" + {needed}")),
        [(first, last)] => {
            let span = doc.offset(*first)..doc.end(*last);
            if doc.text.get(span.clone())?.contains('/') { return None; }
            Edit::new(span, needed)
        }
        _ => {
            let span = doc.offset(start + 2)..after;
            // Preserve comments between bounds, even when two or more
            // weaker bounds would otherwise be simplified at once.
            if doc.text.get(span.clone())?.contains('/') {
                return None;
            }
            kept.push(&needed);
            Edit::new(span, kept.join(" + "))
        }
    };
    Some((title, edit))
}

#[cfg(rv_scanner)]
pub(super) fn import(doc: &Document, name: &str) -> Option<Edit> {
    let (at, text) = scanner::rv_editor_use(
        name.to_owned(), STANDARD_MODULES.iter().any(|(m, _)| *m == name),
        doc.imports.contains_key(name), !doc.namespace.is_empty(), doc.word(2) == ";",
        doc.text.clone(), doc.offset(0) as u64, doc.end(2) as u64,
    )?;
    Some(Edit::new(at as usize..at as usize, text))
}

#[cfg(not(rv_scanner))]
pub(super) fn import(doc: &Document, name: &str) -> Option<Edit> {
    if !STANDARD_MODULES.iter().any(|(m, _)| *m == name) || doc.imports.contains_key(name) {
        return None;
    }
    let newline = if doc.text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let (at, text) = if doc.namespace.is_empty() {
        let line = doc.text[..doc.offset(0)].rfind('\n').map_or(0, |i| i + 1);
        (line, format!("use std {name};{newline}"))
    } else if doc.word(2) == ";" {
        (doc.end(2), format!("{newline}use std {name};"))
    } else {
        return None;
    };
    Some(Edit::new(at..at, text))
}

fn compiler_hint(project: &Project, error: &str) -> Option<(PathBuf, String, Edit)> {
    for path in &project.index.owned {
        let Some(details) = error
            .strip_prefix(path.to_str()?)
            .and_then(|s| s.strip_prefix(':'))
        else {
            continue;
        };
        #[cfg(rv_scanner)]
        let (line, column, message, insert_only) = {
            let (line, column, message, insert) =
                scanner::rv_editor_hint(details.to_owned(), usize::MAX as u64)?;
            (line as usize, column as usize, message, insert)
        };
        #[cfg(not(rv_scanner))]
        let (line, column, message, insert_only) = {
            let (line, rest) = details.split_once(':')?;
            let (column, message) = rest.split_once(": ")?;
            // A similarly spelled user-defined name may mean something else.
            // Only use exact compiler suggestions about registered modules
            // and missing statement delimiters. The combined edits are rechecked.
            let first = message.lines().next()?;
            if !(first.starts_with("expected ;, got ")
                || first.starts_with("unknown standard module ")
                || first.starts_with("unknown value ")
                || first.starts_with("unknown ") && first.contains(" operation "))
            {
                return None;
            }
            (line.parse().ok()?, column.parse().ok()?, message, first.starts_with("unknown value "))
        };
        let doc = &project.index.files[path];
        let byte = doc.lines.scalar(&doc.text, line, column);
        let i = doc.token(byte)?;
        if doc.offset(i) != byte {
            return None;
        }
        let (title, edit) = suggestion(doc, i, message.as_ref())?;
        if insert_only && !edit.span.is_empty() {
            return None;
        }
        return Some((path.clone(), title, edit));
    }
    None
}

#[cfg(rv_scanner)]
fn update(project: &mut Project, path: &Path, mut edits: Vec<Edit>) -> Result<()> {
    let doc = project.index.files.get_mut(path).unwrap();
    edits.sort_by_key(|edit| edit.span.start);
    let changes = scanner::RvList::new(edits.into_iter().map(|edit| {
        (edit.span.start as u64, edit.span.end as u64, edit.text)
    }).collect());
    let text = scanner::rv_editor_apply(doc.text.clone(), changes)
        .ok_or_else(|| format!("{}: overlapping or invalid edit", path.display()))?;
    *doc = Document::new(doc.uri.clone(), text);
    Ok(())
}

#[cfg(not(rv_scanner))]
fn update(project: &mut Project, path: &Path, mut edits: Vec<Edit>) -> Result<()> {
    let doc = project.index.files.get_mut(path).unwrap();
    edits.sort_by_key(|edit| edit.span.start);
    let mut text = doc.text.clone();
    let mut previous = text.len();
    for edit in edits.into_iter().rev() {
        if edit.span.end > previous || text.get(edit.span.clone()).is_none() {
            return Err(format!("{}: overlapping or invalid edit", path.display()));
        }
        previous = edit.span.start;
        text.replace_range(edit.span, &edit.text);
    }
    *doc = Document::new(doc.uri.clone(), text);
    Ok(())
}

fn writable(path: &Path) -> Result<()> {
    let error = |e| format!("{}: {e}", path.display());
    let meta = path.symlink_metadata().map_err(error)?;
    if !meta.is_file() || meta.permissions().readonly() {
        return Err(format!(
            "{}: expected a writable regular file",
            path.display()
        ));
    }
    Ok(())
}

pub(super) fn run(mut project: Project, check_only: bool, dry: bool) -> Result<()> {
    let mut actions = vec![];
    while let Err(error) = project.analyze() {
        let Some((path, title, edit)) = compiler_hint(&project, &error) else {
            return Err(error);
        };
        if actions.len() >= 64 {
            return Err(format!("too many corrections, no files changed\n{error}"));
        }
        let (line, column) = project.index.files[&path]
            .lines
            .human(&project.index.files[&path].text, edit.span.start);
        actions.push(format!("{}:{line}:{column}: {title}", path.display()));
        update(&mut project, &path, vec![edit])?;
    }

    let mut changes = vec![];
    for path in &project.index.owned {
        let doc = &project.index.files[path];
        let mut edits = vec![];
        for issue in lint::warnings(&project.index, doc, &[]) {
            if let Some(edit) = issue.edit {
                let (line, column) = doc.lines.human(&doc.text, edit.span.start);
                let before = &doc.text[edit.span.clone()];
                let change = if edit.text.is_empty() {
                    format!("remove {before:?}")
                } else {
                    format!("replace {before:?} with {:?}", edit.text)
                };
                actions.push(format!(
                    "{}:{line}:{column}: {} ({change})",
                    path.display(),
                    issue.message
                ));
                edits.push(edit);
            }
        }
        if !edits.is_empty() {
            changes.push((path.clone(), edits));
        }
    }
    for (path, edits) in changes {
        update(&mut project, &path, edits)?;
    }
    let changed: Vec<_> = project
        .index
        .owned
        .iter()
        .filter(|path| project.index.files[*path].text != project.original[*path])
        .collect();
    #[cfg(rv_scanner)]
    {
        use scanner::rv_EditorWrite as Step;
        let mut originals = project.original.iter();
        scanner::rv_editor_commit(
            scanner::RvList::new(actions), changed.len() as u64, project.original.len() as u64, check_only, dry,
            || {
                // Compile the complete snapshot without running dependency build scripts.
                let result = check::compiler(&project.index)?;
                Ok((!result.status.success()).then(|| String::from_utf8_lossy(&result.stderr).trim().to_owned()))
            },
            |message| println!("{message}"),
            |step, i| match step {
                Step::v_Compare => {
                    let (path, original) = originals.next().expect("one check per input");
                    if fs::read_to_string(path).as_ref().ok() == Some(original) {
                        Ok(())
                    } else {
                        Err(format!("{} changed during inspection", path.display()))
                    }
                }
                Step::v_Writable => writable(changed[i as usize]),
                Step::v_Replace | Step::v_Restore => {
                    let path = changed[i as usize];
                    let original = &project.original[path];
                    let edited = &project.index.files[path].text;
                    if step == Step::v_Replace {
                        super::super::format::save(path, original, edited)
                    } else {
                        super::super::format::save(path, edited, original)
                            .map_err(|reason| format!("{}: {reason}", path.display()))
                    }
                }
            },
        )
    }
    #[cfg(not(rv_scanner))]
    {
        if changed.is_empty() {
            println!("No automatic fixes");
            return Ok(());
        }
        // The snapshot compiler checks all files with the normal native backend
        // and disables Cargo. It cannot execute dependency build scripts.
        let result = check::compiler(&project.index)?;
        if !result.status.success() {
            return Err(format!(
                "proposed edits failed verification, no files changed\n{}",
                String::from_utf8_lossy(&result.stderr).trim()
            ));
        }
        for action in &actions {
            println!("{action}");
        }
        if check_only {
            return Err(format!("{} automatic fixes available", actions.len()));
        }
        if dry {
            println!(
                "Would apply {} edits in {} files",
                actions.len(),
                changed.len()
            );
            return Ok(());
        }
        for path in &changed {
            writable(path)?;
        }
        for (path, original) in &project.original {
            if fs::read_to_string(path).as_ref().ok() != Some(original) {
                return Err(format!("{} changed during inspection", path.display()));
            }
        }
        for (index, &path) in changed.iter().enumerate() {
            if let Err(mut error) = super::super::format::save(
                path,
                &project.original[path],
                &project.index.files[path].text,
            ) {
                // Undo earlier replacements only if they still contain our edits.
                for &prior in changed[..index].iter().rev() {
                    if let Err(reason) = super::super::format::save(
                        prior,
                        &project.index.files[prior].text,
                        &project.original[prior],
                    ) {
                        error.push_str(&format!(
                            "\ncould not restore {}: {reason}",
                            prior.display()
                        ));
                    }
                }
                return Err(error);
            }
        }
        println!("Applied {} edits in {} files", actions.len(), changed.len());
        Ok(())
    }
}
