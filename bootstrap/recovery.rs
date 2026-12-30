// SPDX-License-Identifier: GPL-3.0-only
//! Retry source analysis only after a parse failure. Each retry uses new
//! scopes, type variables and imports. Repaired input is diagnostic-only.
use super::{function_bodies, options, tokenize_file, Path, Report, Source};
use std::path::PathBuf;

pub(crate) struct Failure {
    pub path: PathBuf,
    pub offset: usize,
    pub missing_end: bool,
}

// The diagnostic and both fix clients use the same set of statement starts.
pub(crate) fn statement_start(word: &str) -> bool {
    #[cfg(rv_scanner)]
    { super::super::scanner::rv_statement_start(word.to_owned()) }
    #[cfg(not(rv_scanner))]
    { matches!(word, "let" | "return" | "if" | "while" | "for" | "match" | "loop"
        | "break" | "continue" | "defer" | "spawn") }
}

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

#[cfg(rv_scanner)]
use super::super::scanner::{recovery_plan, rv_Recovery as Plan};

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

pub(crate) fn collect<S: AsRef<str>>(
    message: String,
    mut failure: Failure,
    sources: &[(&Path, S)],
    report: Option<&Report>,
    project: &super::Libraries,
) -> String {
    let mut errors = vec![message];
    let Ok(mut files) = sources
        .iter()
        .map(|(path, text)| tokenize_file(path, text.as_ref(), None))
        .collect::<super::Result<Vec<_>>>()
    else {
        return errors.remove(0);
    };
    // Limit failed reparses as well as emitted diagnostics. An unbalanced
    // edit or an error in the header never triggers speculative recovery.
    for _ in 1..8 {
        let Some(i) = sources.iter().position(|&(path, _)| path == failure.path) else {
            break;
        };
        if !failure.isolate(&mut files[i]) {
            break;
        }
        // Reparse with fresh declarations, retaining the same package
        // identities and target rules even when names overlap.
        let mut check = options(project.host_declarations);
        check.ownership = project.ownership.clone();
        check.target = project.target;
        check.synchronous = project.synchronous;
        let Err(more) = super::super::compile_pass(sources, &mut check, files.clone(), report)
        else {
            break;
        };
        errors.push(more);
        let Some(next) = check.failure else { break };
        failure = next;
    }
    errors.join("\n")
}
