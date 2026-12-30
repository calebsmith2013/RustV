// SPDX-License-Identifier: GPL-3.0-only
//! Retain source locations while the compiler still has the original input.
//! The editor and machine-readable CLI never have to split a rendered path.
use super::json::quote;
#[cfg(rv_scanner)]
use super::scanner;
#[cfg(not(target_arch = "wasm32"))]
use super::Result;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Report {
    #[cfg(not(target_arch = "wasm32"))]
    pub host: std::cell::Cell<bool>,
    entries: RefCell<Vec<String>>,
    package: Option<String>,
    spans: RefCell<BTreeMap<PathBuf, SourceMap>>,
}

struct SourceMap {
    ends: BTreeMap<usize, usize>,
    #[cfg(rv_scanner)]
    checkpoints: Option<scanner::RvList<(u64, u64)>>,
}

#[cfg(rv_scanner)]
pub(super) fn source_bytes(text: &str) -> impl Fn(u64) -> u64 + '_ {
    move |i| text.as_bytes().get(i as usize).map_or(256, |&b| b as u64)
}

#[cfg(rv_scanner)]
fn fallback_end(text: &str, start: usize) -> usize {
    scanner::rv_diagnostic_fallback(start as u64, source_bytes(text)) as usize
}

#[cfg(not(rv_scanner))]
fn fallback_end(text: &str, start: usize) -> usize {
    let tail = &text[start..];
    let mut chars = tail.char_indices();
    let Some((_, first)) = chars.next() else {
        return start;
    };
    if first == '_' || first.is_ascii_alphanumeric() {
        return start
            + tail
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
    }
    if matches!(first, '"' | '\'') {
        let mut escaped = false;
        for (pos, c) in chars {
            if c == '\n' || c == '\r' {
                break;
            }
            if !escaped && c == first {
                return start + pos + 1;
            }
            escaped = !escaped && c == '\\';
        }
    }
    start + first.len_utf8()
}

#[cfg(rv_scanner)]
pub(super) fn token_end(text: &str, start: usize, next: usize, word: &str) -> usize {
    let original = text.get(start..).filter(|s| s.starts_with(word)).map(|_| word.len() as u64);
    let bound = if text.is_char_boundary(next) { next } else { start };
    scanner::rv_diagnostic_end(start as u64, bound as u64, original, source_bytes(text)) as usize
}

// Floating point spellings are normalized by the scanner. The replacement
// can be either shorter or longer than the actual source (e.g. 1.25e+3).
// The following token still starts at its original byte position.
#[cfg(not(rv_scanner))]
pub(super) fn token_end(text: &str, start: usize, next: usize, word: &str) -> usize {
    if text.as_bytes().get(start).is_some_and(u8::is_ascii_digit) {
        let tail = text.get(start..next).unwrap_or_default();
        return start
            + tail
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'+' | b'-'))
                .count();
    }
    if text.get(start..).is_some_and(|s| s.starts_with(word)) {
        start + word.len()
    } else {
        fallback_end(text, start)
    }
}

#[cfg(not(rv_scanner))]
fn related_note(site: String, label: String) -> String {
    format!(r#"{{"location":{site},"message":{label}}}"#)
}

impl Report {
    fn location(&self, file: &Path, text: &str, offset: usize) -> String {
        let start = text.floor_char_boundary(offset.min(text.len()));
        // Recover the exact original token (including numeric suffixes and
        // compound operators) only when the file actually has a diagnostic.
        let mut spans = self.spans.borrow_mut();
        let index = spans.entry(file.to_owned()).or_insert_with(|| {
            let mut starts = vec![];
            let words = super::tokens(text, &mut starts).unwrap_or_default();
            starts.push(text.len());
            let ends = starts
                .windows(2)
                .zip(words)
                .map(|(positions, word)| {
                    let [at, next] = [positions[0], positions[1]];
                    (at, token_end(text, at, next, &word))
                })
                .collect();
            SourceMap {
                ends,
                #[cfg(rv_scanner)]
                checkpoints: None,
            }
        });
        let end = index.ends
            .get(&start)
            .copied()
            .unwrap_or_else(|| fallback_end(text, start));
        #[cfg(rv_scanner)]
        {
            let (points, line, column) = scanner::rv_diagnostic_position(
                index.checkpoints.take(), start as u64, source_bytes(text),
            );
            index.checkpoints = Some(points);
            scanner::rv_diagnostic_location(
                quote(&file.to_string_lossy()), line, column, start as u64, end as u64,
            )
        }
        #[cfg(not(rv_scanner))]
        {
            let before = &text[..start];
            let line = 1 + before.bytes().filter(|&c| c == b'\n').count();
            let column = 1 + before.rsplit('\n').next().unwrap().chars().count();
            format!(
                r#"{{"path":{},"line":{line},"column":{column},"start":{start},"end":{end}}}"#,
                quote(&file.to_string_lossy())
            )
        }
    }

    #[cfg(rv_scanner)]
    fn add(&self, at: &str, code: Option<&str>, message: &str, related: &str) {
        let entry = scanner::rv_diagnostic_entry(
            self.package.clone(), code.map(str::to_owned), message.into(), at.into(),
            related.into(), |s| quote(&s),
        );
        self.entries.borrow_mut().push(entry);
    }

    #[cfg(not(rv_scanner))]
    fn add(&self, at: &str, code: Option<&str>, message: &str, related: &str) {
        let mut rows = message.split("\n  = ");
        let title = quote(rows.next().unwrap_or_default());
        let help = rows.map(quote).collect::<Vec<_>>().join(",");
        let code = code.map(quote).unwrap_or_else(|| "null".into());
        let package = self
            .package
            .as_deref()
            .map(|name| format!(r#""package":{},"#, quote(name)))
            .unwrap_or_default();
        self.entries.borrow_mut().push(format!(
            r#"{{{package}"severity":"error","code":{code},"message":{title},"location":{at},"help":[{help}],"related":[{related}]}}"#
        ));
    }

    pub fn source(&self, path: &Path, source: &str, offset: usize, code: Option<&str>, message: &str) {
        self.add(&self.location(path, source, offset), code, message, "");
    }

    #[cfg(rv_scanner)]
    pub fn conflict<S: AsRef<str>>(
        &self, path: &Path, source: &str, issue: &super::inference::Issue, files: &[(&Path, S)],
    ) {
        if self.entries.borrow().len() >= 64 { return; }
        let (at, message, related) = scanner::rv_problem_entry(
            super::diagnostics::problem(issue), super::diagnostics::REMOVE_SEMICOLON.into(),
            |pos| self.location(path, source, pos as usize),
            |i, pos| {
                let (file, text) = &files[i as usize];
                self.location(file, text.as_ref(), pos as usize)
            },
        );
        self.add(&at, Some(issue.code), &message, &related);
    }

    #[cfg(not(rv_scanner))]
    pub fn conflict<S: AsRef<str>>(
        &self,
        path: &Path,
        source: &str,
        issue: &super::inference::Issue,
        files: &[(&Path, S)],
    ) {
        if self.entries.borrow().len() >= 64 {
            return;
        }
        let at = self.location(path, source, issue.offset);
        let mut message = issue.title.clone();
        super::diagnostics::suggest(&mut message, issue);
        let mut related = String::new();
        if let Some(super::inference::Hint::RemoveSemicolon(pos)) = issue.hint {
            let site = self.location(path, source, pos);
            let label = quote(super::diagnostics::REMOVE_SEMICOLON);
            related = related_note(site, label);
        } else if let Some((_, definition)) = issue.call {
            let (file, text) = &files[definition.file];
            let site = self.location(file, text.as_ref(), definition.offset);
            let label = quote(&format!("{} defined here", definition.kind));
            related = related_note(site, label);
        }
        self.add(&at, Some(issue.code), &message, &related);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn take(&self, error: Option<&str>) -> String {
        if let Some(message) = error {
            if self.entries.borrow().is_empty() {
                self.add("null", None, message, "");
            }
        }
        self.entries.take().join(",")
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn check(files: &[std::ffi::OsString]) -> Result<()> {
    use super::{check_options, frontend, workspace};
    let report = Report::default();
    let result = (|| {
        let check_options::Options {
            inputs: mut args, library, target, workspace, ..
        } = check_options::take(files.to_vec(), true)?;
        if workspace {
            let group = workspace::Group::load(&args)?;
            let mut failed = false;
            for project in &group.projects {
                let member = Report {
                    package: Some(project.name.clone()),
                    ..Report::default()
                };
                let result = project.source_check(library, Some(&member), target);
                if let Err(error) = result {
                    failed = true;
                    if member.entries.borrow().is_empty() {
                        member.add("null", None, &error, "");
                    }
                    report.entries.borrow_mut().extend(member.entries.take());
                }
                if member.host.get() {
                    report.host.set(true);
                }
            }
            if failed {
                return Err("workspace check failed".into());
            }
            return Ok(());
        }
        let packages = workspace::expand(&mut args, None)?
            .map(|p| p.packages)
            .unwrap_or_default();
        frontend::source_check(&args, library, None, Some(&report), &packages, target)
    })();
    let diagnostics = report.take(result.as_ref().err().map(String::as_str));
    let required = if report.host.get() { r#","requires":["host"]"# } else { "" };
    println!(
        r#"{{"format":"rustv-check-v1","ok":{},"diagnostics":[{diagnostics}]{required}}}"#,
        result.is_ok()
    );
    result
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn run(args: &[std::ffi::OsString]) -> Result<()> {
    if check(args).is_err() {
        std::process::exit(1);
    }
    Ok(())
}
