// SPDX-License-Identifier: GPL-3.0-only
//! Seed-only counterpart of compiler/syntax.rv. Mirror the generated enum
//! shapes so lowering and source mapping can be shared with the RustV parser.
#![allow(non_camel_case_types)]
use std::sync::Arc;

pub(super) enum rv_Statement {
    v_For,
    v_Return(bool),
    v_While,
    v_Exit(String),
    v_Bind {
        p_name: String,
        p_mutable: bool,
        p_pattern: bool,
    },
    v_Assignment,
    v_Spawn,
    v_Branch(bool),
    v_Evaluate,
    v_Failure(String),
}

pub(super) enum rv_Primary {
    v_Code(String),
    v_Interpolation,
    v_Group,
    v_Conditional,
    v_Match,
    v_List,
    v_Number(String),
    v_Negative(String),
    v_Bytes {
        p_value: String,
        p_hex: bool,
    },
    v_Collection(String),
    v_Embedded {
        p_path: String,
        p_string: bool,
    },
    v_Wrap {
        p_left: String,
        p_right: String,
        p_prefix: bool,
    },
    v_Name(String),
    v_Failure(String),
}

fn assignment(words: &[String]) -> bool {
    let mut next = 1;
    loop {
        match words.get(next).map(String::as_str) {
            Some(".") => next += 2,
            Some("[") => {
                let mut depth = 1;
                next += 1;
                while depth > 0 {
                    match words.get(next).map(String::as_str) {
                        Some("[") => depth += 1,
                        Some("]") => depth -= 1,
                        None => return false,
                        _ => {}
                    }
                    next += 1;
                }
            }
            _ => break,
        }
    }
    words
        .get(next)
        .is_some_and(|word| matches!(word.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%="))
}

fn expected(word: &str, target: &str) -> String {
    match word {
        "" => "unexpected end of file".into(),
        "@}" => format!("expected {target} before the end of the interpolation field"),
        _ => format!("expected {target}, got {word}"),
    }
}

pub(super) fn statement(
    words: Arc<Vec<String>>,
    pos: usize,
    in_loop: bool,
) -> (rv_Statement, usize) {
    use rv_Statement::*;
    let at = |i| words.get(i).map(String::as_str).unwrap_or("");
    let word = at(pos);
    let next = pos + 1;
    match word {
        "for" => (v_For, pos),
        "return" if at(next) == ";" => (v_Return(false), next + 1),
        "return" => (v_Return(true), next),
        "while" => (v_While, next),
        "break" | "continue" if !in_loop => (v_Failure(format!("{word} outside a loop")), next),
        "break" | "continue" if at(next) != ";" => (
            v_Failure(expected(at(next), ";")),
            (next + 1).min(words.len()),
        ),
        "break" | "continue" => (v_Exit(word.into()), next + 1),
        "let" => {
            let mutable = at(next) == "mut";
            let i = next + usize::from(mutable);
            let name = at(i);
            if name.is_empty() {
                return (v_Failure("unexpected end of file".into()), i);
            }
            let pattern = matches!(name, "true" | "false" | "-" | "[")
                || name.starts_with(|c: char| c.is_ascii_digit() || c == '"')
                || name == "_" && matches!(at(i + 1), "=" | "as")
                || at(i + 1) == "("
                || at(i + 1) == ":" && at(i + 2) == ":";
            if !pattern && !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
                return (v_Failure(format!("expected identifier, got {name}")), i + 1);
            }
            (
                v_Bind {
                    p_name: name.into(),
                    p_mutable: mutable,
                    p_pattern: pattern,
                },
                i + 1,
            )
        }
        _ if assignment(&words[pos..]) => (v_Assignment, pos),
        "spawn" => (v_Spawn, pos),
        "if" | "match" => (v_Branch(word == "if"), next),
        _ => (v_Evaluate, pos),
    }
}

fn collection(words: &[String], bound: bool) -> bool {
    if words.first().is_none_or(|s| s != "<") {
        return false;
    }
    if !bound {
        return true;
    }
    let mut depth = 0;
    for (i, word) in words.iter().enumerate() {
        match word.as_str() {
            "<" => depth += 1,
            ">" => {
                depth -= 1;
                if depth == 0 {
                    return matches!(&words[i+1..],[a,b,..] if a=="(" && b==")");
                }
            }
            "," | "." => (),
            _ if word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') => (),
            _ => return false,
        }
    }
    false
}

pub(super) fn primary(
    words: Arc<Vec<String>>,
    pos: usize,
    bound: bool,
    external: bool,
    synchronous: bool,
) -> (rv_Primary, usize) {
    use rv_Primary::*;
    let at = |i| words.get(i).map(String::as_str).unwrap_or("");
    let word = at(pos);
    let next = pos + 1;
    let after = at(next);
    let wrap = |left: &str, right: &str, prefix: bool| {
        (
            v_Wrap {
                p_left: left.into(),
                p_right: right.into(),
                p_prefix: prefix,
            },
            next + usize::from(!prefix),
        )
    };
    match word {
        "" => (v_Failure("unexpected end of file".into()), pos),
        "@text" => (v_Interpolation, next),
        "@}" => (
            v_Failure("expected an expression before the end of the interpolation field".into()),
            next,
        ),
        "," | ";" | ")" | "]" | "}" => (
            v_Failure(format!("expected an expression before {word}")),
            next,
        ),
        "true" | "false" => (v_Code(word.into()), next),
        "if" => (v_Conditional, next),
        "match" => (v_Match, next),
        "[" => (v_List, next),
        "(" if after == ")" => (v_Code("()".into()), next + 1),
        "(" => (v_Group, next),
        "!" => wrap("(!{ let operand: bool = ", "; operand })", true),
        "~" => wrap("(!RvInteger::bits(", "))", true),
        "-" if after.starts_with(|c: char| c.is_ascii_digit()) && after.ends_with("i64") => {
            (v_Negative(after.into()), next + 1)
        }
        "-" => wrap("(-", ")", true),
        _ if word.starts_with('"') => {
            let before = pos.checked_sub(1).map(at).unwrap_or("");
            let left = matches!(after, "==" | "!=")
                && matches!(
                    before,
                    "(" | "{" | "if" | "while" | "return" | "=" | "&&" | "||" | ","
                );
            let right = matches!(before, "==" | "!=")
                && matches!(after, ";" | "," | ")" | "]" | "{" | "}" | "&&" | "||");
            let value = if !external && (left || right) {
                word.into()
            } else {
                format!("String::from({word})")
            };
            (v_Code(value), next)
        }
        _ if word.starts_with(|c: char| c.is_ascii_digit()) => (v_Number(word.into()), next),
        "b" | "hex" if after.starts_with('"') => (
            v_Bytes {
                p_value: after.into(),
                p_hex: word == "hex",
            },
            next + 1,
        ),
        "list" | "map" | "set" if collection(&words[next..], bound) => {
            (v_Collection(word.into()), next)
        }
        _ if after == "(" => match word {
            "borrow" => wrap("&(", ")", false),
            "owned" => wrap("(", ").to_owned()", false),
            "rust_result" => wrap("(", ").map_err(|error| error.to_string())", false),
            "await_rust" if synchronous => {
                (v_Failure("await_rust needs the async runtime".into()), next)
            }
            "await_rust" => wrap("(", ").await", false),
            "some" => wrap("Option::Some(", ")", false),
            "ok" => wrap("Result::Ok(", ")", false),
            "err" => wrap("Result::Err(", ")", false),
            "none" | "embed_bytes" | "embed_text" if at(next + 1).is_empty() => {
                (v_Failure("unexpected end of file".into()), next + 1)
            }
            "none" if at(next + 1) != ")" => (v_Failure(expected(at(next + 1), ")")), next + 2),
            "none" => (v_Code("Option::None".into()), next + 2),
            "embed_bytes" | "embed_text" => (
                v_Embedded {
                    p_path: at(next + 1).into(),
                    p_string: word == "embed_text",
                },
                next + 2,
            ),
            _ => (v_Name(word.into()), next),
        },
        _ => (v_Name(word.into()), next),
    }
}
