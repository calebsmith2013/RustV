// SPDX-License-Identifier: GPL-3.0-only
//! Retry source analysis only after a parse failure. Each retry uses new
//! scopes, type variables and imports. Repaired input is diagnostic-only.
#[cfg(not(rv_scanner))]
use super::function_bodies;
use super::{options, tokenize_file, Path, Report, Source};
use std::path::PathBuf;

pub(crate) struct Failure {
    pub path: PathBuf,
    pub offset: usize,
    pub missing_end: bool,
}

// Seed diagnostics and fixes share the statement starters.
#[cfg(not(rv_scanner))]
pub(crate) fn statement_start(word: &str) -> bool {
    matches!(word, "let" | "return" | "if" | "while" | "for" | "match" | "loop"
        | "break" | "continue" | "defer" | "spawn")
}

#[cfg(rv_scanner)]
pub(crate) fn add_hint(words: &[String], at: usize, message: &mut String) -> bool {
    let (missing, hint) = super::super::scanner::rv_recovery_hint(
        std::mem::take(message), at as u64, |i| words[i as usize].clone(),
    );
    *message = hint;
    missing
}

#[cfg(not(rv_scanner))]
pub(crate) fn add_hint(words: &[String], at: usize, message: &mut String) -> bool {
    let word = words[at].as_str();
    let missing_end = message.starts_with("expected ;, got ") && statement_start(word);
    if missing_end {
        message.push_str(&format!("\n  = insert `;` before `{word}`"));
    } else if message == "expected an expression before ;" && at > 0 && words[at - 1] == "=" {
        message.push_str("\n  = provide a value after `=`");
    } else if let Some(name) = message.strip_prefix("cannot modify immutable binding ") {
        if words[..at].windows(2).any(|p| p[0] == "let" && p[1] == name) {
            let hint = format!("\n  = declare `let mut {name}` if this binding should change");
            message.push_str(&hint);
        }
    }
    missing_end
}

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
enum Plan {
    v_Semicolon,
    v_Remove(u64, u64),
    v_Body,
}

#[cfg(not(rv_scanner))]
fn recovery_plan(
    words: &mut Vec<String>,
    open: usize,
    close: usize,
    at: usize,
    missing_end: bool,
) -> Plan {
    let mut start = open + 1;
    let mut depth = 0;
    for pos in start..close {
        let word = words[pos].as_str();
        match word {
            "{" | "@{" => depth += 1,
            "}" | "@}" if depth == 0 => return Plan::v_Body,
            "}" | "@}" => depth -= 1,
            _ => (),
        }
        if pos < at && depth == 0 && word == "}" && pos + 1 < close
            && matches!(words[start].as_str(), "if" | "match" | "while" | "for" | "loop" | "defer")
            && statement_start(&words[pos + 1])
        {
            start = pos + 1;
        }
        if pos == at && missing_end {
            return Plan::v_Semicolon;
        }
        if word != ";" || depth != 0 {
            continue;
        }
        if pos < at {
            start = pos + 1;
            continue;
        }
        match words[start].as_str() {
            "let" => {
                let name = start + if words[start + 1] == "mut" { 2 } else { 1 };
                if name >= pos
                    || !words[name]
                        .as_bytes()
                        .first()
                        .is_some_and(|&c| c.is_ascii_alphabetic() || c == b'_')
                    || !matches!(words[name + 1].as_str(), "=" | ":")
                    || words[pos + 1..close].contains(&words[name])
                {
                    return Plan::v_Body;
                }
            }
            "return" | "if" | "match" | "while" | "for" | "loop" => return Plan::v_Body,
            _ => (),
        }
        return Plan::v_Remove(start as u64, (pos + 1) as u64);
    }
    Plan::v_Body
}

#[cfg(not(rv_scanner))]
impl Failure {
    fn isolate(&self, file: &mut Source) -> bool {
        let Some(at) = file.starts.iter().rposition(|&start| start == self.offset) else {
            return false;
        };
        let symbols = super::super::symbols::source_symbols(&mut file.words);
        let openings = symbols
            .iter()
            .filter(|item| {
                file.words[item.first] == "fn"
                    && file.words.get(item.end).is_some_and(|word| word == "{")
            })
            .map(|item| item.end)
            .collect();
        let Some(body) = function_bodies(&mut file.words, openings)
            .into_iter()
            .find(|body| body.open < at && at <= body.close)
        else {
            return false;
        };
        let Source { words, starts } = file;
        let (open, close) = (body.open, body.close);
        match recovery_plan(words, open, close, at, self.missing_end) {
            Plan::v_Semicolon => {
                words.insert(at, ";".into());
                starts.insert(at, self.offset);
            }
            Plan::v_Remove(first, next) => {
                let range = first as usize..next as usize;
                words.drain(range.clone());
                starts.drain(range);
            }
            Plan::v_Body => {
                if words[open + 1] == "@elided" {
                    return false;
                }
                words.splice(open + 1..close, ["@elided".into()]);
                starts.splice(open + 1..close, [starts[open]]);
            }
        }
        true
    }
}

// A retry can only edit the diagnostic copy of a file. Apply exactly
// the same splice to its token storage and original position map.
#[cfg(rv_scanner)]
impl Failure {
    fn isolate(&self, file: &mut Source) -> bool {
        use super::super::scanner::{rv_recovery_edit, with_words};
        let Source { words, starts } = file;
        let edit = with_words(words, |tokens| {
            rv_recovery_edit(tokens, starts.len() as u64, |i| starts[i as usize] as u64,
                self.offset as u64, self.missing_end)
        });
        let Some((first, end, insert)) = edit else { return false };
        let range = first as usize..end as usize;
        starts.splice(range.clone(), insert.as_ref().map(|(_, offset)| *offset as usize));
        words.splice(range, insert.map(|(word, _)| word));
        true
    }
}

pub(crate) fn collect<S: AsRef<str>>(
    message: String,
    failure: Failure,
    sources: &[(&Path, S)],
    report: Option<&Report>,
    project: &super::Libraries,
) -> String {
    let Ok(mut files) = sources
        .iter()
        .map(|(path, text)| tokenize_file(path, text.as_ref(), None))
        .collect::<super::Result<Vec<_>>>()
    else {
        return message;
    };
    let mut pending = Some(failure);
    let retry = || {
        let failure = pending.take()?;
        let i = sources.iter().position(|&(path, _)| path == failure.path)?;
        if !failure.isolate(&mut files[i]) { return None; }
        // Keep the original package identities even when names overlap.
        let mut check = options(project.host_declarations);
        check.ownership = project.ownership.clone();
        check.target = project.target;
        check.synchronous = project.synchronous;
        let more = super::super::compile_pass(sources, &mut check, files.clone(), report).err()?;
        pending = check.failure;
        Some(more)
    };
    #[cfg(rv_scanner)]
    {
        super::super::scanner::rv_recovery_messages(message, retry)
    }
    #[cfg(not(rv_scanner))]
    {
        let mut retry = retry;
        let mut errors = vec![message];
        for _ in 1..8 {
            let Some(more) = retry() else { break };
            errors.push(more);
        }
        errors.join("\n")
    }
}
