// SPDX-License-Identifier: GPL-3.0-only
//! Seed-only counterpart of compiler/syntax.rv. Mirror the generated enum
//! shapes so lowering and source mapping can be shared with the RustV parser.
#![allow(non_camel_case_types)]
use std::sync::Arc;

pub(super) enum rv_Statement {
    v_For,
    v_Return(bool),
    v_Defer,
    v_While,
    v_Loop,
    v_BreakValue,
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
    v_Loop,
    v_TryBlock(String),
    v_List,
    v_Number,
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
    v_Name,
    v_Failure(String),
}

// Mirror compiler/transfers.rv. Only a single, unconditional argument may
// consume the old binding before the assignment restores it.
pub(super) fn rebind_argument(words: Arc<Vec<String>>, first: usize) -> Option<usize> {
    let word = |i: usize| words.get(i).map_or("", String::as_str);
    let identifier = |w: &str| w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let name = word(first + 2);
    let target = word(first);
    if !identifier(name) { return None; }
    let mut pos = first + 3;
    let mut found = None;
    if word(pos) == "." {
        if !identifier(word(pos + 1)) { return None; }
        if name == target { found = Some(first + 2); }
        pos += 2;
    } else if name == target { return None; }
    if word(pos) != "(" { return None; }
    pos += 1;
    while word(pos) != ")" {
        let arg = word(pos);
        if arg == "(" && word(pos + 1) == ")" {
            pos += 2;
        } else {
            if !identifier(arg) && !arg.starts_with(|c: char| c.is_ascii_digit() || c == '"') { return None; }
            if arg == target && found.replace(pos).is_some() { return None; }
            pos += 1;
        }
        if word(pos) == ")" { break; }
        if word(pos) != "," { return None; }
        pos += 1;
    }
    pos += 1;
    if word(pos) == "?" { pos += 1; }
    found.filter(|_| word(pos) == ";")
}

pub(super) fn final_input(words: Arc<Vec<String>>, first: usize, block: usize) -> Option<usize> {
    let word = |i: usize| words.get(i).map(String::as_str);
    let mut input = first + 3;
    let mut next;
    if word(first)? == "let" {
        if word(first + 1)? == "mut" { input += 1; }
        if word(input - 1)? != "=" || word(input + 1)? != ";" { return None; }
        next = input + 2;
    } else {
        if word(first + 1)? != "(" { return None; }
        while word(input)? == "." { input += 2; }
        if word(input)? != "," { return None; }
        input += 1;
        if word(input + 1)? == "," && word(input + 2)? != ")" { input += 2; }
        if word(input)? == word(first + 2)? { return None; }
        next = input + 1;
        if word(next)? == "," { next += 1; }
        if word(next)? != ")" || word(next + 1)? != ";" { return None; }
        next += 2;
    }
    let name = word(input)?;
    if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') { return None; }
    if block != 0 {
        let mut local = false;
        for i in (block.max(first.saturating_sub(64))..first).rev() {
            if matches!(word(i)?, "{" | "@{" | "}" | "|" | "||") { return None; }
            if word(i)? == name && word(i + 1)? == "="
                && (i > block && word(i - 1)? == "let"
                    || i >= block + 2 && word(i - 2)? == "let" && word(i - 1)? == "mut")
            {
                local = true;
                break;
            }
        }
        if !local { return None; }
    }
    for i in next..=input + 64 {
        match word(i)? {
            token if token == name => return None,
            "}" => return Some(input),
            "{" | "@{" | "spawn" | "fn" | "|" | "||" => return None,
            _ => (),
        }
    }
    None
}

pub(super) fn return_end(words: Arc<Vec<String>>, open: usize, explicit: bool) -> usize {
    let mut depth = 1;
    let mut value = true;
    for pos in open + 1..words.len().min(open + 65) {
        match words[pos].as_str() {
            "(" => { depth += 1; value = true; }
            ")" if depth == 1 => {
                let mut end = pos + 1;
                if matches!(&words[end..], [dot, slot, ..] if dot == "." && slot.starts_with(|c: char| c.is_ascii_digit())) {
                    end += 2;
                }
                let tail = &words[end..];
                if explicit && matches!(tail, [semi, end, ..] if semi == ";" && end == "}")
                    || !explicit && tail.first().is_some_and(|token| token == "}")
                {
                    return end;
                }
                return 0;
            }
            ")" if depth > 1 => { depth -= 1; value = false; }
            "." if !value && words.get(pos + 1).is_some_and(|w| w.starts_with(
                |c: char| c.is_ascii_alphanumeric() || c == '_')) && !words.get(pos + 2).is_some_and(|w| w == "(") => value = true,
            "," => value = true,
            "+" | "-" if !value => value = true,
            ":" if words[pos - 1] == ":" || words.get(pos + 1).is_some_and(|w| w == ":") => value = true,
            word if value && word.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '"') => {
                value = false;
            }
            _ => return 0,
        }
    }
    0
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
        || words.get(next..).and_then(super::bit_assignment).is_some()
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
        "defer" => (v_Defer, next),
        "return" if at(next) == ";" => (v_Return(false), next + 1),
        "return" => (v_Return(true), next),
        "while" => (v_While, next),
        "loop" if at(next) == "{" => (v_Loop, next),
        "break" | "continue" if !in_loop => (v_Failure(format!("{word} outside a loop")), next),
        "break" if !matches!(at(next), "" | ";" | "}" | "@}") => (v_BreakValue, next),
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
            let pattern = matches!(name, "true" | "false" | "-" | "[" | "(")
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
                    return words.get(i + 1).is_some_and(|next| next == "[")
                        || matches!(&words[i+1..],[a,b,..] if a=="(" && b==")");
                }
            }
            "," | "." | "(" | ")" => (),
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
        "loop" if after == "{" => (v_Loop, next),
        "try" if matches!(after, "option" | "result") => (v_TryBlock(after.into()), next + 1),
        "[" => (v_List, next),
        "(" if after == ")" => (v_Code("()".into()), next + 1),
        "(" => (v_Group, next),
        "!" => wrap("(!{ let operand: bool = ", "; operand })", true),
        "~" => wrap("(!RvInteger::bits(", "))", true),
        "-" if after.starts_with(|c: char| c.is_ascii_digit()) && super::super::integers::Integer::literal(after).signed => {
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
        _ if word.starts_with(|c: char| c.is_ascii_digit()) => (v_Number, next),
        "b" | "hex" if after.starts_with('"') => (
            v_Bytes {
                p_value: after.into(),
                p_hex: word == "hex",
            },
            next + 1,
        ),
        "map" | "set" | "array" if !bound && after == "[" => (v_Collection(word.into()), next),
        "list" | "map" | "set" | "array" if collection(&words[next..], bound) => {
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
            _ => (v_Name, next),
        },
        _ => (v_Name, next),
    }
}

// Seed counterpart of compiler/patterns.rv. Each result includes the first
// unread token so the driver can point at a malformed payload or field.
pub(super) enum rv_PatternHead {
    v_Any,
    v_List,
    v_Tuple,
    v_Constant,
    v_Boolean(bool),
    v_Literal,
    v_Integer,
    v_Local,
    v_Imported,
    v_Named,
    v_Empty,
    v_Wrapped(String),
    v_Failure(String),
}

pub(super) fn pattern_head(
    words: Arc<Vec<String>>,
    start: usize,
    depth: usize,
    constant: bool,
    imported: bool,
    library: bool,
) -> (rv_PatternHead, usize) {
    use rv_PatternHead::*;
    let at = |i| words.get(i).map(String::as_str).unwrap_or("");
    let word = at(start);
    let pos = start + 1;
    let next = at(pos);
    let qualified = next == ":" && at(pos + 1) == ":";
    let form = match word {
        _ if depth > 96 => v_Failure("pattern nesting exceeds 96 levels".into()),
        "_" => v_Any,
        "[" => v_List,
        "(" => v_Tuple,
        _ if constant && !qualified && next != "(" => v_Constant,
        "true" | "false" => v_Boolean(word == "true"),
        _ if word.starts_with('"') => v_Literal,
        _ if word == "-" || word.starts_with(|ch: char| ch.is_ascii_digit()) => v_Integer,
        _ if !word.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_') =>
            v_Failure(format!("expected a pattern, got {word}")),
        _ if imported => v_Imported,
        _ if qualified || library => v_Named,
        _ if depth > 0 && next != "(" => v_Local,
        "ok" | "err" | "some" | "none" => {
            if next != "(" {
                return (v_Failure(expected(next, "(")), pos + usize::from(!next.is_empty()));
            }
            if word != "none" {
                return (v_Wrapped(word.into()), pos + 1);
            }
            let close = at(pos + 1);
            if close != ")" {
                return (v_Failure(expected(close, ")")), pos + 1 + usize::from(!close.is_empty()));
            }
            return (v_Empty, pos + 2);
        }
        _ => v_Failure(format!("unknown variant pattern {word}")),
    };
    (form, pos)
}

pub(super) enum rv_PatternPath {
    v_Record,
    v_Unit(String),
    v_Tuple(String),
    v_Fields(String),
    v_Failure(String),
}

fn pattern_name(words: &[String], pos: usize) -> Result<String, String> {
    let word = words.get(pos).ok_or("unexpected end of file")?;
    if word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        Ok(word.clone())
    } else {
        Err(format!("expected identifier, got {word}"))
    }
}

pub(super) fn pattern_path(words: Arc<Vec<String>>, start: usize) -> (rv_PatternPath, usize) {
    use rv_PatternPath::*;
    let at = |i| words.get(i).map(String::as_str).unwrap_or("");
    if at(start) == "{" {
        return (v_Record, start + 1);
    }
    let name = match pattern_name(&words, start) {
        Ok(name) => name,
        Err(message) => return (v_Failure(message), (start + 1).min(words.len())),
    };
    match at(start + 1) {
        "(" => (v_Tuple(name), start + 2),
        ":" if at(start + 2) == ":" => match at(start + 3) {
            "{" => (v_Fields(name), start + 4),
            word => (v_Failure(expected(word, "{")), (start + 4).min(words.len())),
        },
        _ => (v_Unit(name), start + 1),
    }
}

pub(super) enum rv_PatternField {
    v_Rest,
    v_Named(String),
    v_Short(String),
    v_Failure(String),
}

pub(super) fn pattern_field(words: Arc<Vec<String>>, start: usize) -> (rv_PatternField, usize) {
    use rv_PatternField::*;
    let at = |i| words.get(i).map(String::as_str).unwrap_or("");
    if at(start) == ".." {
        return if at(start + 1) == "}" {
            (v_Rest, start + 1)
        } else {
            (v_Failure(".. must be last in a field pattern".into()), start + 1)
        };
    }
    match pattern_name(&words, start) {
        Err(message) => (v_Failure(message), (start + 1).min(words.len())),
        Ok(name) if at(start + 1) == ":" => (v_Named(name), start + 2),
        Ok(name) => (v_Short(name), start + 1),
    }
}

// Mirror compiler/callbacks.rv without using the bootstrapped parser.
pub(super) fn callback_value(
    words: Arc<Vec<String>>, first: usize, local: bool, declared: bool, factory: bool,
) -> bool {
    let Some((name, mut tail)) = words.get(first..).and_then(|rest| rest.split_first()) else { return false };
    match name.as_str() {
        "|" | "||" => return false,
        "if" | "match" | "(" => return true,
        _ => {}
    }
    let qualified = tail.first().is_some_and(|token| token == ".");
    if qualified { tail = tail.get(2..).unwrap_or_default(); }
    if let [a, b, open, rest @ ..] = tail {
        if a == ":" && b == ":" && open == "<" {
            let mut depth = 1;
            tail = &[];
            for (i, token) in rest.iter().enumerate() {
                match token.as_str() {
                    "<" => depth += 1,
                    ">" if i == 0 || rest[i - 1] != "-" => depth -= 1,
                    _ => continue,
                }
                if depth == 0 {
                    tail = &rest[i + 1..];
                    break;
                }
            }
        }
    }
    let next = tail.first().map(String::as_str);
    if !qualified && declared && matches!(next, Some("," | ")")) { return false; }
    if local { return true; }
    if qualified { return next == Some("("); }
    if next != Some("(") { return next == Some("["); }
    if factory { return true; }
    let mut depth = 0;
    for (i, token) in tail.iter().enumerate() {
        match token.as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => continue,
        }
        if depth == 0 {
            return tail.get(i + 1).is_some_and(|s| matches!(s.as_str(), "[" | "." | "?" | "("));
        }
    }
    false
}

pub(super) fn callback_once(words: Arc<Vec<String>>, body: usize, at: usize, name: &str) -> bool {
    if body >= at || at >= words.len() || words[body] != "{" || words[at] != name {
        return false;
    }
    let mut depth = 1;
    for (index, token) in words.iter().enumerate().skip(body + 1) {
        match token.as_str() {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 { return index > at; }
            }
            "while" | "for" | "loop" if index < at => return false,
            _ if index != at && token == name => return false,
            _ if token.contains('{') && token.contains(name) => return false,
            _ => {}
        }
    }
    false
}

// Seed counterpart of local_list in compiler/transfers.rv.
pub(super) fn local_list(words: Arc<Vec<String>>, name: usize, first: usize) -> Option<usize> {
    let target = &words[name];
    let mut depth = 0;
    let mut pushed = false;
    let token = |i: usize| words.get(i).map_or("", String::as_str);
    for pos in first..words.len().min(first + 384) {
        match token(pos) {
            "}" if depth == 0 => return pushed.then_some(pos),
            "}" => depth -= 1,
            "{" => depth += 1,
            "||" | "|" | "spawn" | "@{" => return None,
            "push" | "list_len" if token(pos + 1) != "(" => return None,
            word if word == target => {
                let prev = token(pos - 1);
                let next = token(pos + 1);
                let simple = prev == "(" && !matches!(token(pos - 3), "." | ":");
                if simple && token(pos - 2) == "push" && next == "," {
                    pushed = true;
                } else if simple && token(pos - 2) == "list_len" && next == ")" {
                    // A length read.
                } else if next == "[" && !simple && prev != "." {
                    let op = token(pos + 3);
                    if op != "]"
                        && (!matches!(op, "+" | "-" | "&" | "%")
                            || !token(pos + 4).as_bytes().first()?.is_ascii_digit()
                            || token(pos + 5) != "]")
                    {
                        return None;
                    }
                    let lead = token(pos + 2).as_bytes().first()?;
                    if !(lead.is_ascii_alphanumeric() || *lead == b'_') || assignment(&words[pos..])
                    {
                        return None;
                    }
                } else if pushed
                    && depth == 0
                    && matches!(prev, "}" | ";" | "return")
                    && (next == "}" || (next == ";" && token(pos + 2) == "}"))
                {
                    return Some(pos);
                } else {
                    return None;
                }
            }
            _ => (),
        }
    }
    None
}

// Seed equivalent of compiler/arrays.rv for explicit length arguments.
pub(super) fn length_argument_end(words: Arc<Vec<String>>, start: usize) -> usize {
    let mut depth = 0;
    for (i, word) in words.iter().enumerate().skip(start) {
        match word.as_str() {
            "(" => depth += 1,
            ")" | ">" | "," if depth == 0 => return i,
            ")" => depth -= 1,
            ";" | "}" => return i,
            _ => (),
        }
    }
    words.len()
}
