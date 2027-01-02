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

// Independent seed for compiler/statement_ends.rv.
pub(super) enum rv_StatementEnd {
    v_Standalone,
    v_Tail(bool),
    v_Discard(bool, bool, bool),
}

pub(super) fn branch_boundary(words: Arc<Vec<String>>, at: usize, complete: bool) -> bool {
    match words.get(at).map(String::as_str) {
        Some("(") => true,
        Some("|" | "||") => !complete,
        Some("[") => !complete || words.get(at + 1).is_some_and(|word| word == "for"),
        _ => false,
    }
}

pub(super) fn statement_end(
    words: Arc<Vec<String>>, first: usize, end: usize, branch: bool, evaluated: bool,
) -> rv_StatementEnd {
    use rv_StatementEnd::*;
    let next = words.get(end).map(String::as_str);
    if next == Some("}") { return v_Tail(!branch); }
    let explicit = next == Some(";");
    if branch && !explicit { return v_Standalone; }
    let last = explicit && words.get(end + 1).is_some_and(|word| word == "}");
    let mutation = evaluated && matches!(words.get(first..),
        Some([name, open, ..]) if open == "(" && rv_mutation_call(name.clone()).is_some());
    v_Discard(explicit, last, mutation)
}

// Independent seed for compiler/statement_results.rv.
pub(super) enum rv_StatementEffect {
    v_Expect(u64, bool),
    v_Discard(Option<u64>, Option<u64>),
}

pub(super) fn rv_finish_statement(
    form: rv_StatementEnd, mut body: String, expected: u64, lint: bool, mut infer: impl FnMut(bool) -> u64,
) -> (String, rv_StatementEffect) {
    use rv_StatementEnd::*;
    match form {
        v_Standalone => (body, rv_StatementEffect::v_Expect(infer(true), false)),
        v_Tail(newline) => {
            if newline { body.push('\n'); }
            (body, rv_StatementEffect::v_Expect(expected, true))
        }
        v_Discard(explicit, last, mutation) => {
            let warn = explicit && lint;
            let tail = last && expected != 0 && expected != infer(true);
            let ty = (warn || tail).then(|| infer(false));
            if mutation { body.insert_str(0, "let _ = "); }
            body.push_str(";\n");
            (body, rv_StatementEffect::v_Discard(ty.filter(|_| warn), ty.filter(|_| tail)))
        }
    }
}

// Independent seed for the two single-use wait callbacks.
pub(super) fn rv_wait_callback(target: String) -> bool {
    matches!(target.as_str(), "rustv_modules::task::rv_timeout" | "rustv_modules::task::rv_run_until")
}

pub(super) fn rv_wait_inputs(count: u64, word: impl Fn(u64) -> String, local: impl Fn(String) -> bool) -> bool {
    count >= 8 && word(1) == "," && word(3) == "," && word(4) == "|" && local(word(0))
        && (word(2).as_bytes().first().is_some_and(u8::is_ascii_digit) || local(word(2)))
}

// Independent seed for compiler/runtime_calls.rv.
#[derive(Clone, Copy)]
pub(super) enum rv_RuntimeFamily {
    v_Ordinary, v_Game, v_Frame, v_Task, v_Job, v_Retry, v_Server, v_MapWords, v_CombineWords, v_Move,
}

pub(super) fn rv_runtime_call(target: String) -> (rv_RuntimeFamily, Option<(u64, u64, String)>) {
    use rv_RuntimeFamily::*;
    let family = match target.as_str() {
        "lantern::rv_run" | "lantern::rv_sketch" => v_Game,
        "lantern::rv_frame" => v_Frame,
        "rustv_modules::http::rv_serve" => v_Server,
        "rustv_modules::native::rv_map_words" => v_MapWords,
        "rustv_modules::native::rv_combine_words" => v_CombineWords,
        "rustv_modules::engine::rv_move" => v_Move,
        _ => match target.strip_prefix("rustv_modules::task::rv_") {
            Some("submit" | "fork" | "parallel_map" | "map_limit" | "try_map") => v_Job,
            Some("retry" | "retry_until") => v_Retry,
            Some(_) => v_Task,
            None => v_Ordinary,
        },
    };
    let lantern = match target.as_str() {
        "lantern::rv_run" => Some((3, 3, "window settings, initial state and an update callback")),
        "lantern::rv_sketch" => Some((4, 2, "a title, width, height and a draw callback")),
        "lantern::rv_pattern" => Some((3, 2, "width, height and a color callback")),
        "lantern::rv_shade" => Some((2, 3, "an image and a fragment callback")),
        "lantern::rv_routes_for" => Some((3, 1, "a grid, goal and a callback that tests for walls")),
        "lantern::rv_draw_grid" => Some((4, 2, "a frame, layout, grid and a drawing callback")),
        _ => None,
    };
    (family, lantern.map(|(count, arity, hint)| (count, arity, hint.to_owned())))
}

pub(super) fn rv_runtime_issue(
    target: String, lantern: bool, restriction: impl Fn(String) -> Option<String>,
) -> Option<String> {
    match target.as_str() {
        "rv_await_rust" | "rv_sleep" => {
            let name = &target[3..];
            restriction(name.into()).or_else(|| Some(format!("{name} needs the async runtime")))
        }
        _ if lantern && target != "lantern::rv_routes_for" => target.strip_prefix("lantern::rv_")
            .map(|name| format!("lantern.{name} needs the async runtime")),
        _ => None,
    }
}

pub(super) fn rv_parameter_callback(
    family: rv_RuntimeFamily, position: u64, declared: Option<u64>, lantern: Option<(u64, u64)>,
    standard: bool, library: impl Fn() -> Option<u64>,
) -> Option<u64> {
    use rv_RuntimeFamily::*;
    if declared.is_some() { return declared; }
    if let Some((count, arity)) = lantern {
        if count.checked_sub(1) == Some(position) { return Some(arity); }
    }
    if standard { return library(); }
    match (family, position) {
        (v_MapWords, 5) | (v_Move, 6 | 7) => Some(2),
        (v_CombineWords, 5) => Some(3),
        (v_Server, 2) => Some(1),
        _ => None,
    }
}

// Seed dispatch for compiler/callable_inputs.rv and compiler/runtime_calls.rv.
#[derive(Clone, Copy)]
pub(super) enum rv_CallableSource {
    v_Named, v_Local, v_LocalList, v_Callback, v_Writable, v_Frozen,
}

// Mirror compiler/spawn_calls.rv without depending on the generated scanner.
pub(super) fn rv_spawn_head(
    words: Arc<Vec<String>>, first: u64, denial: Option<String>, playground: bool, synchronous: bool,
    binding: impl Fn(String) -> rv_CallableSource,
) -> Result<(u64, String, bool), (u64, String)> {
    use rv_CallableSource::*;
    if first >= words.len() as u64 { return Err((words.len() as u64, "unexpected end of file".into())); }
    let pos = first + 1;
    if let Some(message) = denial { return Err((pos, message)); }
    if playground { return Err((pos, "spawn requires the native scheduler".into())); }
    if synchronous { return Err((first, "spawn needs the async runtime".into())); }
    if words.get(pos as usize).is_some_and(|word| word == "@}") {
        return Err((pos + 1, "expected an identifier before the end of the interpolation field".into()));
    }
    let next = (pos + 1).min(words.len() as u64);
    let target = pattern_name(&words, pos as usize).map_err(|message| (next, message))?;
    let owned = match binding(target.clone()) {
        v_Local => words.get(next as usize).is_some_and(|token| token == "("),
        v_Callback | v_Writable | v_Frozen => {
            return Err((next, "spawn requires an owned function or a named function".into()));
        }
        _ => false,
    };
    Ok((next, target, owned))
}

pub(super) enum rv_SpawnChild {
    v_Named(String),
    v_Stored(Vec<String>),
}

pub(super) fn rv_spawn_finish(
    target: String, child: rv_SpawnChild, decorate: impl FnOnce(String, String) -> String,
) -> Result<String, String> {
    let call = match child {
        rv_SpawnChild::v_Stored(values) => format!("{target}.rv_call({})", super::tuple_code(values)),
        rv_SpawnChild::v_Named(code) => code,
    };
    let call = decorate(target.clone(), call);
    if target.starts_with("::") {
        return Err("wrap a Rust call in a RustV function to spawn it".into());
    }
    Ok(format!("{{let child = {call}; tasks.push(schedule(Box::pin(async move {{ child.await; }})));}}\n"))
}

pub(super) enum rv_CallbackRoute {
    v_Action, v_Stored, v_Job, v_Named(bool, bool),
}

pub(super) struct rv_CallbackPlan {
    pub p_route: rv_CallbackRoute,
    pub p_stored: bool,
    pub p_writable: bool,
    pub p_borrowed: bool,
}

pub(super) fn rv_callback_plan(
    family: rv_RuntimeFamily, declared: Option<bool>, standard: bool, lantern: bool, synchronous: bool,
    source: rv_CallableSource, literal: bool, value: impl Fn() -> bool,
) -> Result<rv_CallbackPlan, String> {
    use rv_RuntimeFamily::*;
    use rv_CallableSource::{v_Callback, v_Writable, v_Frozen};
    let owned = matches!(family, v_Job | v_Server);
    if owned && matches!(source, v_Callback | v_Writable | v_Frozen) {
        return Err(if matches!(family, v_Server) {
            "http.serve needs an owned function or a named function"
        } else {
            "spawned tasks need an owned function or a named function"
        }.into());
    }
    let writable = matches!(family, v_Game | v_Retry) || declared == Some(true);
    let borrowed = matches!((source, writable), (v_Callback, false) | (v_Writable, true));
    let stored = value();
    let route = if !synchronous && declared == Some(true) {
        rv_CallbackRoute::v_Action
    } else if stored {
        rv_CallbackRoute::v_Stored
    } else if owned && literal {
        rv_CallbackRoute::v_Job
    } else {
        let task = matches!(family, v_Task | v_Retry | v_Job);
        rv_CallbackRoute::v_Named(standard || lantern || declared.is_some(), declared.is_some() || standard && !task)
    };
    Ok(rv_CallbackPlan { p_route: route, p_stored: stored, p_writable: writable, p_borrowed: borrowed })
}

pub(super) fn rv_callback_boundary(
    family: rv_RuntimeFamily, declared: bool, operation: impl Fn() -> Option<String>,
) -> Result<(), String> {
    if declared { return Err("pass a function by name or use an inline callback".into()); }
    if matches!(family, rv_RuntimeFamily::v_Game) {
        return Err("pass the Lantern callback by name, without parentheses".into());
    }
    if let Some(label) = operation() { return Err(format!("pass the callback to {label} by name")); }
    Ok(())
}

pub(super) fn rv_thread_argument(family: rv_RuntimeFamily, spawned: bool, callback: bool) -> bool {
    spawned || matches!(family, rv_RuntimeFamily::v_Job) && !callback
}

pub(super) fn rv_runtime_count(
    family: rv_RuntimeFamily, actual: u64, lantern: Option<(u64, u64, String)>,
    callback: Option<u64>, target: impl Fn() -> String,
) -> Result<(), String> {
    if let Some((count, _, hint)) = lantern {
        if actual != count {
            let target = target();
            let name = target.strip_prefix("lantern::rv_").unwrap_or_default();
            return Err(format!("lantern.{name} expects {hint}"));
        }
    }
    if let Some(expected) = callback {
        if actual != expected {
            let target = target();
            let name = target.strip_prefix("p_").unwrap_or_default();
            let need = super::super::declarations::arguments(expected as usize);
            return Err(format!("callback {name} expects {need}, got {actual}"));
        }
    }
    if matches!(family, rv_RuntimeFamily::v_Server) && actual != 3 {
        return Err("http.serve expects a listener, a connection limit and a request handler".into());
    }
    Ok(())
}

pub(super) fn rv_library_count(
    expected: u64, actual: u64, callback: bool, operation: impl Fn() -> String,
) -> Result<(), String> {
    if expected == actual { return Ok(()); }
    let hint = if callback {
        format!("{expected} arguments ending with a callback")
    } else {
        super::super::declarations::arguments(expected as usize)
    };
    Err(format!("{} expects {hint}, got {actual}", operation()))
}

// Seed reader for compiler/argument_items.rv.
pub(super) enum rv_ArgumentItem {
    v_Label(u64, String),
    v_Value(u64),
}

pub(super) fn rv_argument_items(
    words: Arc<Vec<String>>, mut at: u64,
    mut read: impl FnMut(u64, rv_ArgumentItem) -> Result<u64, (u64, String)>,
) -> Result<u64, (u64, String)> {
    let mut named = false;
    let mut index = 0;
    let word = |pos| words.get(pos as usize).map_or("", String::as_str);
    while word(at) != ")" {
        let (colon, qualified) = match &words[at as usize..] {
            [_, mark, next, ..] => (mark == ":", next == ":"),
            _ => (false, false),
        };
        let label = rv_argument_form(named, colon, qualified, || super::super::modules::ident(word(at)))
            .map_err(|issue| if word(at).is_empty() { (at, "unexpected end of file".into()) } else { (at + 1, issue) })?;
        let slot = if label {
            let name = word(at).to_owned();
            let resolved = read(at + 1, rv_ArgumentItem::v_Label(index, name.clone()))?;
            at += 2;
            named = true;
            rv_argument_value(word(at) == ")", word(at) == ",", || name.clone()).map_err(|e| (at + 1, e))?;
            resolved
        } else { index };
        let next = read(at, rv_ArgumentItem::v_Value(slot))?;
        if next <= at || next > words.len() as u64 { return Err((at, "invalid argument cursor".into())); }
        at = next;
        index += 1;
        if word(at) != "," { break; }
        at += 1;
    }
    if word(at) != ")" { return Err((at + u64::from(!word(at).is_empty()), expected(word(at), ")"))); }
    Ok(at + 1)
}

// Seed checks for compiler/argument_labels.rv.
pub(super) fn rv_argument_form(
    named: bool, colon: bool, qualified: bool, identifier: impl Fn() -> bool,
) -> Result<bool, String> {
    if colon && !qualified && identifier() { return Ok(true); }
    if named { return Err("positional arguments must come before named arguments".into()); }
    Ok(false)
}

pub(super) fn rv_argument_position(
    count: Option<u64>, constructor: impl Fn() -> bool, matches: impl Fn(u64) -> bool,
    used: impl Fn(u64) -> bool, name: impl Fn() -> String, unknown: impl Fn() -> String,
) -> Result<u64, String> {
    let Some(width) = count else {
        if constructor() { return Err("use Record::{ field: value } for named record fields".into()); }
        return Err("named arguments need a function declared in RustV source or a standard module operation".into());
    };
    let slot = (0..width).find(|&index| matches(index)).ok_or_else(unknown)?;
    if used(slot) { return Err(format!("argument {} was supplied more than once", name())); }
    Ok(slot)
}

pub(super) fn rv_argument_value(end: bool, comma: bool, name: impl Fn() -> String) -> Result<(), String> {
    if end || comma { return Err(format!("expected a value for argument {}", name())); }
    Ok(())
}

pub(super) fn rv_argument_omission(position: u64, parameter: impl Fn(u64) -> Option<String>) -> String {
    match parameter(position) {
        Some(name) => format!("missing argument {name}"),
        None => String::from("invalid argument position"),
    }
}

// Seed counterpart of the name-resolution precedence in compiler/syntax.rv.
// Scope and module tables live in the driver shared by all stages.
pub(super) enum rv_NameQuery {
    v_Receiver, v_Method, v_Standard, v_Alias, v_ExternalAlias, v_External, v_NativeVariant, v_Library,
}
pub(super) enum rv_NameAction {
    v_Receiver, v_Associated, v_Generic, v_Constructor, v_Variant, v_LibraryConstructor,
    v_Call, v_Read(u64, u64), v_UnknownModule, v_Qualified, v_Stored, v_Failure(String),
}
pub(super) fn name_action(
    words: Arc<Vec<String>>, first: usize, bound: bool, callback: bool, has: impl Fn(rv_NameQuery) -> bool,
) -> rv_NameAction {
    use rv_NameAction::*;
    use rv_NameQuery as Query;
    let Some(token) = words.get(first) else { return v_Failure("expected a name".into()) };
    let suffix = &words[first+1..];
    let dotted = suffix.first().is_some_and(|word| word == ".");
    let member = dotted && suffix.get(2).is_some_and(|word| word == "(");
    let call = suffix.first().is_some_and(|word| word == "(");
    let generic = |suffix: &[String]| {
        let tail = match suffix {
            [dot, _, rest @ ..] if dot == "." => rest,
            _ => suffix,
        };
        matches!(tail, [a, b, open, ..] if a == ":" && b == ":" && open == "<")
    };
    match token.as_str() {
        "Self" if dotted && has(Query::v_Receiver) => v_Receiver,
        _ if dotted && !bound && has(Query::v_Method)
            && !has(Query::v_Standard) && !has(Query::v_Alias) => v_Associated,
        _ if !(dotted && bound) && generic(suffix) => v_Generic,
        _ if suffix.first().is_some_and(|word| word == ":") => v_Constructor,
        _ if dotted && suffix.get(2).is_some_and(|word| word == ":") && has(Query::v_NativeVariant) => v_Variant,
        _ if dotted && suffix.get(2).is_some_and(|word| word == ":") && has(Query::v_Library) => v_LibraryConstructor,
        _ if member && has(Query::v_Alias) || dotted && !bound && has(Query::v_ExternalAlias) => v_Call,
        _ if bound && !call => {
            if callback { return v_Failure(format!("call {token} or pass it to a callback parameter")); }
            let mut pos = first + 1;
            let mut extra = 0;
            while words.get(pos).is_some_and(|word| word == ".")
                && !generic(&words[pos..]) && words.get(pos+2).is_none_or(|word| word != "(") {
                let Some(field) = words.get(pos+1) else { pos += 1; break };
                extra += 3 + field.len();
                pos += 2;
            }
            v_Read(pos as u64, extra as u64)
        }
        _ if (call || dotted && has(Query::v_External)
              || member && (token == "lantern" || has(Query::v_Standard)))
              && token.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') => v_Call,
        _ if member => v_UnknownModule,
        _ if dotted && has(Query::v_Library) => v_Qualified,
        _ => v_Stored,
    }
}

// Unqualified references in compiler/function_references.rv. Resolve
// declarations before array lengths, folded constants and builtins.
pub(super) enum rv_StoredQuery { v_Function, v_Length, v_Builtin }
pub(super) enum rv_StoredName { v_Routine, v_Value(String, String), v_Private(String), v_Missing }
pub(super) fn rv_stored_name(
    restricted: bool, spelling: impl Fn() -> String, has: impl Fn(rv_StoredQuery) -> bool,
    constant: impl Fn() -> Option<(String, String)>,
) -> rv_StoredName {
    use rv_StoredName::*;
    use rv_StoredQuery::*;
    if restricted {
        return v_Private(format!("cannot use the constructor of {} outside its module because it has private fields", spelling()));
    }
    if has(v_Function) { return v_Routine; }
    if has(v_Length) { return v_Value("int".into(), format!("(rv_{} as u64)", spelling())); }
    if let Some((ty, code)) = constant() { return v_Value(ty, code); }
    if has(v_Builtin) { return v_Routine; }
    v_Missing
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
    if first >= words.len() { return None; }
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
        if (arg == "(" && word(pos + 1) == ")")
            || (matches!(arg, "b" | "hex") && word(pos + 1).starts_with('"'))
        {
            pos += 2;
        } else if word(pos + 1) == "[" {
            let index = word(pos + 2);
            if arg == target || !identifier(arg) || index == target
                || (!identifier(index) && !index.starts_with(|c: char| c.is_ascii_digit()))
                || word(pos + 3) != "]"
            {
                return None;
            }
            pos += 4;
        } else if word(pos + 1) == ":" {
            if arg == target || !identifier(arg) || word(pos + 2) != ":" || !identifier(word(pos + 3)) {
                return None;
            }
            pos += 4;
            if word(pos) == "(" {
                pos += 1;
                while word(pos) != ")" {
                    let field = word(pos);
                    if field == target || (!identifier(field) && !field.starts_with(|c: char| c.is_ascii_digit() || c == '"')) {
                        return None;
                    }
                    pos += 1;
                    if word(pos) == ")" { break; }
                    if word(pos) != "," { return None; }
                    pos += 1;
                }
                pos += 1;
            }
        } else {
            if !identifier(arg) && !arg.starts_with(|c: char| c.is_ascii_digit() || c == '"') { return None; }
            if arg == target && found.replace(pos).is_some() { return None; }
            pos += 1;
            while !matches!(word(pos), ")" | ",") {
                if arg == target || arg.starts_with('"') { return None; }
                if !matches!(word(pos), "+" | "-" | "*" | "/" | "%" | "==" | "!=" | "<" | "<=" | ">" | ">=") {
                    return None;
                }
                let operand = word(pos + 1);
                if operand == target || (!identifier(operand) && !operand.starts_with(|c: char| c.is_ascii_digit())) {
                    return None;
                }
                pos += 2;
            }
        }
        if word(pos) == ")" { break; }
        if word(pos) != "," { return None; }
        pos += 1;
    }
    pos += 1;
    if word(pos) == "?" { pos += 1; }
    found.filter(|_| word(pos) == ";")
}

// Keep the source seed independent of the compiler being generated.
fn final_tuple_input(words: &[String], call: usize) -> Option<usize> {
    let token = |i: usize| words.get(i).map(String::as_str);
    let name = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let head = token(call)?;
    if !name(head) || token(call + 1)? != "(" || rv_mutation_call(head.to_owned()).is_some() {
        return None;
    }
    let input = call + 2;
    let value = token(input)?;
    if !name(value) || head == value { return None; }
    let mut pos = input + 1;
    while token(pos)? == "," {
        pos += 1;
        if pos - input > 24 { return None; }
        let arg = token(pos)?;
        if arg == ")" { break; }
        if arg == value || !(name(arg) || arg.starts_with(|c: char| c.is_ascii_digit())) {
            return None;
        }
        pos += 1;
    }
    if token(pos)? != ")" || token(pos + 1)? != ";" { return None; }
    final_scope(words, input, pos + 2, 0)
}

fn final_scope(words: &[String], input: usize, pos: usize, mut depth: usize) -> Option<usize> {
    let subject = words.get(input)?;
    for i in pos..=input + 384 {
        match words.get(i)?.as_str() {
            word if word == subject => return None,
            "{" => depth += 1,
            "}" if depth == 0 => return Some(input),
            "}" => depth -= 1,
            "@{" | "spawn" | "fn" | "|" => return None,
            _ => (),
        }
    }
    None
}

fn final_unwrap(words: &[String], tag: usize) -> Option<usize> {
    let [kind, open, binding, close, eq, subject, fallback, start, ..] = words.get(tag..)? else {
        return None;
    };
    let name = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    if !matches!(kind.as_str(), "some" | "ok" | "err") || open != "(" || !name(binding)
        || close != ")" || eq != "=" || !name(subject) || fallback != "else" || start != "{"
    {
        return None;
    }
    final_scope(words, tag + 5, tag + 8, 1)
}

pub(super) fn final_match(words: Arc<Vec<String>>, first: usize) -> Option<usize> {
    if first >= words.len() { return None; }
    let token = |i: usize| words.get(i).map(String::as_str);
    let name = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let mut pos = first;
    let mut tuple = false;
    if token(pos)? == "let" {
        pos += 1;
        if matches!(token(pos)?, "some" | "ok" | "err") {
            return final_unwrap(&words, pos);
        }
        if token(pos)? == "mut" { pos += 1; }
        if token(pos)? == "(" {
            pos += 1;
            while token(pos)? != ")" {
                if pos - first >= 24 || !name(token(pos)?) { return None; }
                pos += 1;
                if token(pos)? != "," { break; }
                tuple = true;
                pos += 1;
            }
            if token(pos)? != ")" { return None; }
        } else if !name(token(pos)?) {
            return None;
        }
        if token(pos + 1)? != "=" { return None; }
        pos += 2;
    }
    if tuple && token(pos)? != "match" { return final_tuple_input(&words, pos); }
    if token(pos)? != "match" || token(pos + 2)? != "{" { return None; }
    let input = pos + 1;
    let subject = token(input)?;
    if !name(subject) { return None; }
    final_scope(&words, input, pos + 3, 1)
}

pub(super) fn index_receiver(words: Arc<Vec<String>>, first: usize) -> bool {
    if words.get(first).is_none_or(|word| word != "[") { return false; }
    let mut depth = 0;
    for pair in words[first..].windows(2).take(16) {
        let previous = pair[0].as_str();
        match pair[1].as_str() {
            "]" => return depth == 0,
            "(" => match previous {
                "[" | "(" | "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<" => depth += 1,
                _ => return false,
            },
            ")" => {
                if depth == 0 || previous == "(" { return false; }
                depth -= 1;
            }
            "[" | "{" | "@{" | "," | ".." | "..=" => return false,
            _ => (),
        }
    }
    false
}

pub(super) fn field_binding(words: Arc<Vec<String>>, first: usize, end: usize) -> bool {
    if first < 3 || first >= end || end >= words.len()
        || words[first - 3] != "let" || words[first - 1] != "=" || words[end] != "]"
        || words.get(end + 1).is_none_or(|word| word != ";")
    {
        return false;
    }
    let name = &words[first - 2];
    let root = &words[first];
    let tail = &words[end + 2..];
    let mut used = false;
    for (at, word) in tail.iter().take(128).enumerate() {
        match word.as_str() {
            "}" => return used,
            "{" | "@{" | "spawn" | "fn" | "|" | "||" => return false,
            _ if word == root => return false,
            _ if word == name => {
                if tail.get(at + 1).is_none_or(|token| token != ".")
                    || tail.get(at + 3).is_some_and(|token| matches!(token.as_str(), "(" | ":" | "::"))
                { return false; }
                used = true;
            }
            _ => (),
        }
    }
    false
}

pub(super) fn final_input(words: Arc<Vec<String>>, first: usize, block: usize) -> Option<usize> {
    if first >= words.len() { return None; }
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

// Seed equivalent of compiler/transfers.rv for local and field reads.
pub(super) struct rv_BindingRead {
    pub p_declared: u64,
    pub p_block: u64,
    pub p_limit: u64,
    pub p_transfer: Option<u64>,
    pub p_finish: Option<u64>,
    pub p_scalar: bool,
    pub p_external: bool,
}

pub(super) fn binding_value(
    words: Arc<Vec<String>>, first: usize, end: usize, place: String, site: rv_BindingRead,
    comparison: impl Fn() -> bool,
) -> String {
    let at = Some(first as u64);
    if site.p_finish == at {
        return format!("RvList::from_vec({place})");
    }
    let next = words.get(end).map(String::as_str);
    if site.p_scalar || site.p_transfer == at || first < site.p_limit as usize && final_read(
        words.clone(), first, site.p_limit as usize, site.p_block as usize, site.p_declared as usize,
    ) || site.p_external && next == Some(".")
        || next == Some("[") && index_receiver(words, end) || comparison()
    {
        place
    } else {
        format!("Clone::clone(&{place})")
    }
}

pub(super) fn final_read(
    words: Arc<Vec<String>>, first: usize, end: usize, block: usize, declared: usize,
) -> bool {
    block <= declared && declared <= first && first < end && end <= words.len()
        && !words[first + 1..end].contains(&words[first])
}

pub(super) fn return_end(
    words: Arc<Vec<String>>, start: usize, explicit: bool, imported: impl Fn(&str) -> bool,
) -> usize {
    let input = words.get(start..).unwrap_or_default();
    let name = |word: &str| word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let open = match input {
        [_, end, ..] if !explicit && end == "}" => return start + 1,
        [_, semi, end, ..] if explicit && semi == ";" && end == "}" => return start + 1,
        [paren, ..] if paren == "(" => start,
        [head, paren, ..] if paren == "(" && name(head) => start + 1,
        [head, a, b, _, paren, ..] if a == ":" && b == ":" && paren == "(" && name(head) => start + 4,
        [head, dot, _, paren, ..] if dot == "." && paren == "(" && name(head) && imported(head) => start + 3,
        _ => return 0,
    };
    let mut depth = 1;
    let mut value = true;
    let mut pos = open + 1;
    while pos < words.len().min(open + 65) {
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
                |c: char| c.is_ascii_alphanumeric() || c == '_')) && !words.get(pos + 2).is_some_and(|w| w == "(") => pos += 1,
            "," => value = true,
            "+" | "-" if !value => value = true,
            ":" if words[pos - 1] == ":" || words.get(pos + 1).is_some_and(|w| w == ":") => value = true,
            word if value && word.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '"') => {
                if matches!(&words[pos..], [_, dot, _, open, ..] if dot == "." && open == "(") {
                    if !imported(word) { return 0; }
                    pos += 2;
                }
                value = false;
            }
            _ => return 0,
        }
        pos += 1;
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

// Seed counterpart of type_argument_issue in compiler/types.rv.
pub(super) fn rv_type_argument_issue(module: String, name: String, expected: u64, actual: u64) -> String {
    if expected == actual { return String::new(); }
    let label = match (module.as_str(), name.as_str()) {
        ("", "ok" | "err") => {
            if actual == 2 { return String::new(); }
            return format!("{name} expects 1 or 2 type arguments, got {actual}");
        }
        ("", _) => name,
        ("csv", _) => "typed CSV".into(),
        ("json", "decode" | "decode_at" | "decode_bytes" | "from_value" | "decode_lines" | "next_record")
        | ("http", "read_json") => "JSON decoding".into(),
        _ => format!("{module}.{name}"),
    };
    let suffix = if expected == 1 { "" } else { "s" };
    format!("{label} expects {expected} type argument{suffix}, got {actual}")
}

pub(super) fn rv_byte_expression(literal: String, hex: bool, native: bool) -> Option<String> {
    let input = if hex {
        let digits = &literal[1..literal.len() - 1];
        if digits.len() % 2 != 0 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let mut escaped = String::with_capacity(digits.len() * 2);
        for i in (0..digits.len()).step_by(2) {
            escaped.push_str("\\x");
            escaped.push_str(&digits[i..i + 2]);
        }
        format!("b\"{escaped}\"")
    } else {
        format!("{literal}.as_bytes()")
    };
    Some(if native {
        format!("rustv_modules::native::literal({input})")
    } else if hex {
        format!("std::sync::Arc::<[u8]>::from(&{input}[..])")
    } else {
        format!("std::sync::Arc::<[u8]>::from({input})")
    })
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
    if start >= words.len() {
        return (v_Failure("unexpected end of file".into()), words.len());
    }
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
        Err(message) => return (v_Failure(message), start.saturating_add(1).min(words.len())),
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
        Err(message) => (v_Failure(message), start.saturating_add(1).min(words.len())),
        Ok(name) if at(start + 1) == ":" => (v_Named(name), start + 2),
        Ok(name) => (v_Short(name), start + 1),
    }
}

#[test]
fn pattern_bounds() {
    let words = Arc::new(vec!["_".into()]);
    for start in [1, 2, usize::MAX] {
        let (head, next) = pattern_head(words.clone(), start, 0, true, true, true);
        assert!(matches!(head, rv_PatternHead::v_Failure(_)));
        assert_eq!(next, words.len());
        assert_eq!(pattern_path(words.clone(), start).1, words.len());
        assert_eq!(pattern_field(words.clone(), start).1, words.len());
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

pub(super) fn rv_collection_family(token: String) -> rv_LiteralFamily {
    use rv_LiteralFamily::*;
    match token.as_str() { "map" => v_Map, "set" => v_Set, _ => v_List }
}

pub(super) fn rv_collection_mode(
    kind: rv_LiteralFamily, bracket: bool, closed: impl Fn() -> bool,
) -> (bool, bool) {
    let list = bracket && kind == rv_LiteralFamily::v_List;
    (list, !list && (!bracket || closed()))
}

pub(super) fn rv_collection_code(
    kind: rv_LiteralFamily, key: String, item: String, empty: bool,
) -> String {
    use rv_LiteralFamily::*;
    let ty = match kind {
        v_List => format!("RvList<{key}>"),
        v_Set => format!("RvSet<{key}>"),
        v_Map => format!("RvMap<{key},{item}>"),
    };
    if !empty { return ty; }
    let init = if kind == v_List { "Vec::new()" } else { "" };
    format!("{}::new({init})", ty.replacen('<', "::<", 1))
}

pub(super) fn rv_typed_list(element: String, body: String) -> String {
    format!("{{ let __typed: RvList<{element}> = {body}; __typed }}")
}

pub(super) fn collection_storage(
    kind: rv_LiteralFamily, words: Arc<Vec<String>>, name: usize, at: usize, callback: bool,
    external: bool, bound: impl Fn(&str) -> bool, constructor: impl Fn(&str) -> bool,
) -> Option<usize> {
    if kind == rv_LiteralFamily::v_List && words.get(at).is_some_and(|w| w == ";")
        && !callback && !external && !bound("push") && !bound("list_len")
        && !constructor("rv_list_len") && !constructor("rv_push")
    {
        local_list(words, name, at + 1)
    } else {
        None
    }
}

// Seed counterpart of local_list in compiler/transfers.rv.
fn local_list(words: Arc<Vec<String>>, name: usize, first: usize) -> Option<usize> {
    if name >= first || first >= words.len() { return None; }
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
                let simple = pos >= 3 && prev == "(" && !matches!(token(pos - 3), "." | ":");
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

#[test]
fn transfer_bounds() {
    for start in [0, 1, 2, usize::MAX - 2, usize::MAX - 1, usize::MAX] {
        let empty = Arc::new(Vec::new());
        assert_eq!(rebind_argument(empty.clone(), start), None);
        assert_eq!(return_end(empty.clone(), start, false, |_| true), 0);
        assert_eq!(final_match(empty.clone(), start), None);
        assert_eq!(final_tuple_input(&empty, start), None);
        assert_eq!(final_unwrap(&empty, start), None);
        assert!(!index_receiver(empty.clone(), start));
        assert!(!field_binding(empty.clone(), start, start));
        assert_eq!(final_input(empty.clone(), start, 0), None);
        assert_eq!(local_list(empty, start, start), None);
        assert_eq!(local_list(Arc::new(vec!["x".into()]), 0, start), None);
    }
    let partial = Arc::new(vec!["x".into(), "(".into(), "x".into()]);
    assert_eq!(local_list(partial, 0, 1), None);
}

// Seed equivalent of compiler/array_arguments.rv.
pub(super) enum rv_ArrayArgument {
    v_Type,
    v_Infer,
    v_Length(u64),
}

pub(super) fn rv_array_slot(
    target: String, declared: impl FnOnce() -> bool, slot: impl FnOnce() -> Option<u64>,
) -> Option<(u64, bool)> {
    if super::operations::fixed_array(&target) && !declared() {
        Some((1, true))
    } else {
        Some((slot()?, false))
    }
}

pub(super) fn array_arguments(
    words: Arc<Vec<String>>, start: usize, slot: u64,
    mut read: impl FnMut(usize, rv_ArrayArgument) -> Result<(usize, String), String>,
) -> Result<(usize, Vec<String>), String> {
    let mut at = start;
    let mut types = Vec::new();
    loop {
        let part = if types.len() as u64 != slot {
            rv_ArrayArgument::v_Type
        } else if words.get(at).is_some_and(|w| w == "_") {
            rv_ArrayArgument::v_Infer
        } else {
            rv_ArrayArgument::v_Length(length_argument_end(words.clone(), at) as u64)
        };
        let (end, code) = read(at, part)?;
        types.push(code);
        at = end;
        if !words.get(at).is_some_and(|w| w == ",") { break; }
        at += 1;
        if words.get(at).is_some_and(|w| w == ">") && types.len() as u64 > slot { break; }
    }
    Ok((at, types))
}

pub(super) fn rv_array_dimension(
    first: u64, end: u64, parameter: impl Fn(u64) -> Option<String>,
    evaluate: impl FnOnce() -> Result<u64, String>,
) -> Result<(String, bool), String> {
    for i in first..end {
        if let Some(name) = parameter(i) {
            if end - first == 1 { return Ok((format!("rv_{name}"), true)); }
            return Err("use the const length on its own. Arithmetic on generic lengths is unsupported".into());
        }
    }
    Ok((evaluate()?.to_string(), false))
}

pub(super) fn rv_array_hint(token: String) -> String {
    token.strip_prefix("@#").unwrap_or(&token).to_owned()
}

pub(super) fn rv_array_count(target: String, builtin: bool, count: u64) -> Result<(), String> {
    if builtin && count != 2 {
        let name = target.strip_prefix("rv_").unwrap_or(&target);
        return Err(format!("{name} expects an element type and a constant length"));
    }
    Ok(())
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

#[derive(Clone, Copy, PartialEq)]
pub(super) enum rv_LiteralFamily {
    v_List,
    v_Map,
    v_Set,
}

pub(super) fn rv_comprehension_sink(kind: rv_LiteralFamily) -> &'static str {
    use rv_LiteralFamily::*;
    match kind {
        v_List => "__items.push(__item);",
        v_Set => "RvSet::insert(&mut __items, __item);",
        v_Map => "let (__key, __value) = __item; RvMap::insert(&mut __items, __key, __value);",
    }
}

pub(super) fn rv_iteration_mode(
    range: bool, pair: bool, imported: impl Fn() -> bool, iterator: impl Fn() -> bool,
) -> Result<bool, String> {
    if range && pair { return Err("integer range loop takes one binding".into()); }
    Ok(!range && (imported() || iterator()))
}

pub(super) fn rv_iteration_block(
    prefix: String, guard: Option<String>, sink: Option<rv_LiteralFamily>, close: String,
) -> (String, String, String) {
    if guard.is_none() && sink.is_none() { return (String::new(), prefix, close); }
    let mut start = format!("{{\n{prefix}");
    if let Some(condition) = guard { start.push_str(&format!("if {condition} ")); }
    match sink {
        None => (start, String::new(), "}\n".to_owned() + &close),
        Some(kind) => (start + "{ let __item = ", String::new(),
                       format!("; {} }}\n}}\n{close}", rv_comprehension_sink(kind))),
    }
}

pub(super) fn rv_comprehension_start(kind: rv_LiteralFamily, ty: String) -> String {
    use rv_LiteralFamily::*;
    match kind {
        v_List => "{ let mut __items = Vec::new();\n".into(),
        v_Set => format!("{{ let mut __items: {ty} = RvSet::new();\n"),
        v_Map => format!("{{ let mut __items: {ty} = RvMap::new();\n"),
    }
}

pub(super) fn rv_collection_name(kind: rv_LiteralFamily) -> String {
    use rv_LiteralFamily::*;
    match kind { v_List => "list", v_Set => "set", v_Map => "map" }.into()
}

pub(super) fn rv_comprehension_end(kind: rv_LiteralFamily, closed: bool) -> Result<String, String> {
    if kind == rv_LiteralFamily::v_List {
        if !closed { return Err("expected ] after a list comprehension. Use .. to combine lists".into()); }
        Ok("RvList::from_vec(__items) }".into())
    } else {
        if !closed { return Err(format!("expected ] after a {} comprehension", rv_collection_name(kind))); }
        Ok("__items }".into())
    }
}

// Stage zero lowers loops without calling any generated parser code.
pub(super) fn rv_loop_label(target: Option<u64>) -> String {
    target.map_or_else(String::new, |at| format!("'__rv_loop_{at}: "))
}

pub(super) fn rv_iteration_header(
    target: Option<u64>, first: String, second: Option<String>, source: String,
    range: Option<(String, bool)>, direct: bool, lazy: bool, synchronous: bool,
) -> (String, String) {
    let label = rv_loop_label(target);
    let code = if let Some((end, inclusive)) = range {
        let range = if inclusive { "rv_range_inclusive" } else { "rv_range" };
        format!("{label}for {first} in RvInteger::{range}({source}, {end}) ")
    } else if direct {
        if let Some(value) = second {
            format!("{label}for ({first},{value}) in (0u64..).zip({source}) ")
        } else {
            format!("{label}for {first} in {source} ")
        }
    } else if lazy {
        let (binding, method) = match second {
            Some(value) => (format!("({first},{value})"), "pairs"),
            None => (first, "elements"),
        };
        let wait = if synchronous { "" } else { ".await" };
        return (format!(
            "{{ use rustv_modules::iter::Advance as _; let __rv_source = {source}; \
             let mut __rv_cursor = __rv_source.{method}();\n\
             {label}while let Some({binding}) = __rv_cursor.rustv_next(){wait} "
        ), "}\n".into());
    } else if let Some(value) = second {
        format!("{label}for ({first},{value}) in ({source}).pairs() ")
    } else {
        format!("{label}for {first} in ({source}).elements() ")
    };
    (code, String::new())
}

pub(super) fn rv_while_header(target: Option<u64>, guard: String) -> (String, bool) {
    let label = rv_loop_label(target);
    if guard == "true" { (format!("{label}loop "), false) }
    else { (format!("{label}while {guard} "), true) }
}

#[derive(Clone, Copy)]
pub(super) enum rv_ExitInput {
    v_Empty,
    v_Unit(u64),
    v_Value(u64),
}

pub(super) fn rv_exit_target(
    form: rv_Statement, output: u64, iteration: u64, value_loop: bool,
) -> (super::FlowOp, super::Result<(super::ExitKind, rv_ExitInput)>) {
    use super::ExitKind::{v_Break, v_Continue, v_Return};
    use super::FlowOp::{v_BreakLoop, v_Stop};
    use rv_ExitInput::*;
    match form {
        rv_Statement::v_Return(value) => {
            (v_Stop, Ok((v_Return, if value { v_Value(output) } else { v_Unit(output) })))
        }
        rv_Statement::v_BreakValue if value_loop => (v_BreakLoop, Ok((v_Break, v_Value(iteration)))),
        rv_Statement::v_BreakValue => (v_BreakLoop, Err("only loop can break with a value".into())),
        rv_Statement::v_Exit(word) if word == "break" => {
            (v_BreakLoop, Ok((v_Break, if iteration == 0 { v_Empty } else { v_Unit(iteration) })))
        }
        rv_Statement::v_Exit(_) => (v_Stop, Ok((v_Continue, v_Empty))),
        _ => (v_Stop, Err("expected a control transfer".into())),
    }
}

pub(super) fn rv_exit_statement(
    kind: super::ExitKind, value: bool, words: Arc<Vec<String>>, first: u64, end: u64,
    label: Option<u64>, hint: impl Fn() -> Option<String>, code: String,
) -> String {
    use super::ExitKind::*;
    match kind {
        v_Return if !value => code + "return;\n",
        v_Return => {
            let closure = hint().filter(|_| {
                words[first as usize..end as usize].iter().any(|word| matches!(word.as_str(), "|" | "||"))
            });
            if let Some(ty) = closure {
                format!("return {{ let out: {ty} = {code}; out }};\n")
            } else {
                format!("return {code};\n")
            }
        }
        v_Break if value => rv_loop_jump(label, "break".into(), Some(code)),
        v_Break => code + &rv_loop_jump(label, "break".into(), None),
        _ => code + &rv_loop_jump(label, "continue".into(), None),
    }
}

pub(super) fn rv_loop_jump(target: Option<u64>, mut keyword: String, value: Option<String>) -> String {
    if let Some(at) = target {
        keyword.push_str(&format!(" '__rv_loop_{at}"));
    }
    if let Some(value) = value {
        if target.is_some() && value.starts_with('{') {
            keyword.push_str(&format!(" ({value})"));
        } else {
            keyword.push(' ');
            keyword.push_str(&value);
        }
    }
    keyword.push_str(";\n");
    keyword
}

pub(super) fn rv_attempt_expression(
    target: u64, kind: String, mut block: impl FnMut(String) -> Result<String, String>,
) -> Result<String, String> {
    let mut code = block(rv_attempt_header(target, kind))?;
    code.push_str(") })");
    Ok(code)
}

pub(super) fn rv_propagate_operand(
    value: String, attempt: Option<(u64, u64)>, output: u64, opaque: bool, external: bool,
    pending: bool, probes: bool, mut record: impl FnMut(u64, bool, bool) -> (String, String),
) -> String {
    let exit = match attempt {
        Some((_, ty)) => ty,
        None if !opaque => output,
        None => 0,
    };
    let tracked = pending || probes;
    let actions = record(exit, attempt.is_some(), tracked);
    rv_propagation_code(value, attempt.map(|(at, _)| at), external, tracked.then_some(actions))
}

pub(super) fn rv_attempt_header(target: u64, kind: String) -> String {
    let wrap = if kind == "option" { "Option::Some" } else { "Result::Ok" };
    format!("('__rv_try_{target}: {{ {wrap}(")
}

pub(super) fn rv_propagation_code(
    value: String, target: Option<u64>, external: bool, actions: Option<(String, String)>,
) -> String {
    let Some((hit, failed)) = actions else {
        if let Some(target) = target {
            return format!("(match RvPropagate::branch({value}) {{ Ok(next) => next, Err(exit) => break '__rv_try_{target} exit }})");
        }
        if external { return format!("({value})?"); }
        return format!("(match RvPropagate::branch({value}) {{ Ok(next) => next, Err(exit) => return exit }})");
    };
    let param = if target.is_none() && external { "::<()>" } else { "" };
    let next = if hit.is_empty() { String::from("next") } else { format!("{{ {hit}next }}") };
    let mut code = format!(
        "(match RvPropagate::branch{param}({value}) {{ Ok(next) => {next}, Err(exit) => {{ {failed}"
    );
    if let Some(target) = target {
        code.push_str(&format!("break '__rv_try_{target} exit"));
    } else if external {
        code.push_str("exit?; unreachable!()");
    } else {
        code.push_str("return exit");
    }
    code.push_str(" } })");
    code
}

#[cfg(not(rv_scanner))]
pub(super) fn rv_relay_callback(code: String, original: String, borrowed: bool, writable: bool) -> String {
    match (borrowed, writable) {
        (true, true) => code,
        (false, true) => format!("&mut {{ {code} }}"),
        (true, false) => format!("std::sync::Arc::clone(&p_{original})"),
        (false, false) => format!("std::sync::Arc::new({code})"),
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn rv_relay_parameter(name: String, ty: String, writable: bool) -> (String, String) {
    if writable {
        (format!("{name}: &mut {ty}"), format!("&mut {name}"))
    } else {
        (format!("{name}: std::sync::Arc<{ty}>"), format!("std::sync::Arc::new({name})"))
    }
}

// Independent seed for compiler/call_values.rv. The parser supplies
// resolved names and evaluated argument expressions to both stages.
pub(super) enum rv_SortRead { v_Value(u64), v_Callback(u64) }

pub(super) fn rv_sort_call(
    target: String, types: String, synchronous: bool, inputs: u64, word: impl Fn(u64) -> String,
    mut read: impl FnMut(rv_SortRead) -> Result<(String, bool, u64), String>,
) -> Result<String, String> {
    if inputs < 2 { return Err("missing sorting signature".into()); }
    let (arity, by_key) = rv_sort_callback(target);
    let (items, _, _) = read(rv_SortRead::v_Value(0))?;
    let (key, stored, at) = read(rv_SortRead::v_Callback(arity))?;
    let limit = if by_key && word(at) == "," && word(at + 1) != ")" {
        let (value, _, _) = read(rv_SortRead::v_Value(2))?;
        if inputs < 3 { return Err("missing sort limit type".into()); }
        Some(value)
    } else {
        None
    };
    Ok(rv_sort_expression(by_key, types, items, key, limit, stored, synchronous))
}

pub(super) fn rv_sort_callback(target: String) -> (u64, bool) {
    if target == "rv_sorted_with" { (2, false) } else { (1, true) }
}

pub(super) fn rv_retry_expression(routine: String, named: bool, arguments: String) -> String {
    let call = if named { routine.as_str() } else { "rustv_modules::__rustv_attempts!" };
    format!("Box::pin({call}({arguments})).await")
}

pub(super) fn rv_sort_expression(
    by_key: bool, types: String, items: String, key: String, limit: Option<String>,
    stored: bool, synchronous: bool,
) -> String {
    let wait = if synchronous { "" } else { ".await" };
    if !by_key {
        return format!("rv_sort_with{types}({items}, {key}){wait}");
    }
    let Some(limit) = limit else {
        return format!("rv_sort_keys{types}({items}, {key}){wait}");
    };
    if stored {
        format!("{{let items = {items}; let key = {key}; let limit = {limit}; rv_sort_keys_limit{types}(items, key, limit){wait}}}")
    } else {
        format!("{{let items = {items}; let limit = {limit}; rv_sort_keys_limit{types}(items, {key}, limit){wait}}}")
    }
}

pub(super) struct rv_ValueConstructor {
    pub(super) p_optional: bool,
    variant: &'static str,
    pub(super) p_input: Option<u64>,
    pub(super) p_default_error: bool,
}

pub(super) fn rv_value_constructor(target: String, width: u64) -> Option<rv_ValueConstructor> {
    let (p_optional, variant, p_input) = match target.as_str() {
        "rv_none" => (true, "None", None),
        "rv_some" => (true, "Some", Some(0)),
        "rv_ok" => (false, "Ok", Some(0)),
        "rv_err" => (false, "Err", Some(1)),
        _ => return None,
    };
    Some(rv_ValueConstructor {
        p_optional, variant, p_input,
        p_default_error: !p_optional && width == 1,
    })
}

pub(super) fn rv_value_expression(form: rv_ValueConstructor, types: String, value: String) -> String {
    let owner = if form.p_optional { "Option" } else { "Result" };
    let path = format!("{owner}::<{types}>::{}", form.variant);
    if form.p_input.is_none() { path } else { format!("{path}({value})") }
}

// The seed uses the same source positions and delayed scope queries as
// compiler/subscripts.rv without embedding any generated scanner code.
pub(super) struct rv_IndexInput {
    pub p_value: String,
    pub p_offset: String,
    pub p_sequence: bool,
    pub p_local: bool,
    pub p_external: bool,
}

pub(super) fn subscript_value(
    words: Arc<Vec<String>>, first: usize, open: usize, close: usize, input: rv_IndexInput,
    comparison: impl Fn() -> bool, stable: impl Fn() -> Option<String>,
) -> (String, bool) {
    let rv_IndexInput { p_value: value, p_offset: offset, p_sequence: list,
                        p_local: local, p_external: external } = input;
    let read = || {
        let method = if local { "slice_ref" } else { "element_ref" };
        format!("RvList::{method}(&{value},{offset})")
    };
    if list && first < open && open < close && words.get(close).is_some_and(|s| s == "]") {
        let suffix = &words[close..];
        let project = !external && suffix.get(1).is_some_and(|s| s == ".")
            && suffix.get(3).is_some_and(|s| s != "(" && s != ":");
        let compare = comparison();
        let binding = !external && !project && !compare && field_binding(words, first, close);
        if project || compare || binding {
            if let Some(place) = stable() {
                if compare { return (format!("(*{})", read()), project); }
                if project || place == value { return (read(), project); }
            }
        }
    }
    if local && first < open && open - first == 1 {
        (format!("Clone::clone({})", read()), false)
    } else {
        (format!("({value}).element({offset})"), false)
    }
}

pub(super) fn rv_finish_projection(value: String, scalar: bool) -> String {
    if scalar { value } else { format!("Clone::clone(&{value})") }
}

pub(super) fn rv_subscript_end(inclusive: bool, end: Option<String>) -> Result<String, String> {
    match end {
        Some(value) => Ok(format!("Some({value})")),
        None if inclusive => Err("inclusive slice requires an end index".into()),
        None => Ok("None".into()),
    }
}

pub(super) fn rv_subscript_slice(
    value: String, start: String, end: String, inclusive: bool, borrowed: Option<String>,
) -> String {
    match borrowed {
        Some(text) => format!("RvRead::rv_text_slice({text},{start},{end},{inclusive})"),
        None => format!("RvSlice::slice({value},{start},{end},{inclusive})"),
    }
}

// Preserve index and right-hand-side evaluation order in the Rust seed.
pub(super) fn rv_assignment_index(
    place: String, pos: u64, value: String, last: bool,
) -> (String, String, Option<String>) {
    let name = format!("index_{pos}");
    let setup = format!("let {name}: u64 = {value}; ");
    if last {
        (setup, place, Some(name))
    } else {
        (setup, format!("(*({place}).element_mut({name}))"), None)
    }
}

pub(super) fn rv_assignment_code(
    op: super::Op, spelling: String, setup: String, place: String, element: Option<String>,
    mut value: String, guard: Option<String>, mut locate: impl FnMut(String) -> String,
) -> Result<String, String> {
    use super::Op::*;
    let method = match op {
        v_Store => None,
        v_Add => Some("RvAdd::rv_add_assign"),
        v_Subtract => Some("RvNumber::rv_sub_assign"),
        v_Multiply => Some("RvNumber::rv_mul_assign"),
        v_Divide => Some("RvNumber::rv_div_assign"),
        v_Remainder => Some("RvNumber::rv_rem_assign"),
        v_BitAnd => Some("RvInteger::rv_and_assign"),
        v_BitOr => Some("RvInteger::rv_or_assign"),
        v_BitXor => Some("RvInteger::rv_xor_assign"),
        v_ShiftLeft => Some("RvInteger::rv_shl_assign"),
        v_ShiftRight => Some("RvInteger::rv_shr_assign"),
        _ => return Err(format!("unsupported assignment operator `{spelling}`")),
    };
    if let Some(check) = guard { value = format!("if {check} {{ {value} }} else {{ 0 }}"); }
    if element.is_none() && method.is_none() && setup.is_empty() {
        return Ok(format!("{place} = {value};\n"));
    }
    let value = locate(value);
    let update = if let Some(index) = element {
        let action = match method {
            Some(name) => format!("{name}(item, rhs)"),
            None => "*item = rhs".into(),
        };
        format!("RvWriteIndex::update(&mut {place},{index},|item| {action})")
    } else if let Some(name) = method {
        format!("{name}(&mut {place}, rhs)")
    } else {
        format!("{place} = rhs")
    };
    Ok(format!("{{{setup}let rhs = {value}; {update};}}\n"))
}

// Seed-only checks and emission for updates to collection arguments.
pub(super) struct rv_MutationCall {
    method: &'static str,
    arity: usize,
    append: bool,
}

pub(super) fn rv_mutation_call(name: String) -> Option<rv_MutationCall> {
    let (method, arity, append) = match name.as_str() {
        "push" => ("RvList::append", 1, false),
        "put" => ("RvMap::insert", 2, false),
        "map_set" => ("RvMap::set", 2, false),
        "map_clear" => ("RvMap::clear", 0, false),
        "map_take" => ("RvMap::take_key", 1, false),
        "set_insert" => ("RvSet::insert", 1, false),
        "set_remove" => ("RvSet::remove", 1, false),
        "set_clear" => ("RvSet::clear", 0, false),
        "byte_replace" => ("try_replace_byte", 2, false),
        "list_replace" => ("RvList::replace_at", 2, false),
        "list_pop" => ("RvList::pop", 0, false),
        "list_extend" => ("RvList::extend_list", 1, false),
        "list_truncate" => ("RvList::truncate", 1, false),
        "list_swap" => ("RvList::swap", 2, false),
        "list_reverse" => ("RvList::reverse", 0, false),
        "list_dedup" => ("RvList::dedup", 0, false),
        "list_sort_unstable" => ("RvList::sort_unstable", 0, false),
        "list_sort" => ("RvList::sort", 0, false),
        "list_insert" => ("RvList::insert_at", 2, false),
        "list_remove" => ("RvList::remove_at", 1, false),
        "list_swap_remove" => ("RvList::swap_remove", 1, false),
        "list_split_off" => ("RvList::split_off", 1, false),
        "text_append" => ("String::push_str", 1, true),
        "text_push_codepoint" => ("try_push_codepoint", 1, false),
        "text_clear" => ("String::clear", 0, false),
        _ => return None,
    };
    Some(rv_MutationCall { method, arity, append })
}

pub(super) fn append_input(
    words: Arc<Vec<String>>, root: usize, start: usize, end: usize,
    read: impl Fn() -> Option<String>,
) -> (Option<String>, bool) {
    if root >= start || start >= end || end > words.len() { return (None, false); }
    let suffix = &words[start..end];
    if let [word] = suffix {
        if word.starts_with('"') { return (Some(word.clone()), false); }
    }
    if suffix.contains(&words[root]) { return (None, false); }
    let Some(view) = read() else { return (None, false) };
    (Some(view), suffix.iter().any(|word| word == "["))
}

pub(super) fn counter_update(
    words: Arc<Vec<String>>, first: usize, instrumented: bool,
    same_integer: impl Fn(String, String) -> bool,
) -> bool {
    let Some([open, name, op, literal, semi, close, tail @ ..]) = words.get(first..) else {
        return false;
    };
    !instrumented && open == "{" && semi == ";" && close == "}"
        && matches!(op.as_str(), "+=" | "-=")
        && tail.first().is_none_or(|word| word != "else")
        && same_integer(name.clone(), literal.clone())
}

pub(super) fn rv_mutation_expression(
    call: rv_MutationCall, setup: String, place: String, local: bool,
    mut argument: impl FnMut(bool) -> Result<(String, Option<String>, bool), String>,
) -> Result<String, String> {
    let rv_MutationCall { method, arity, append } = call;
    let code = if arity == 0 {
        format!("{method}(&mut {place})")
    } else {
        let (arg, view, indexed) = argument(append)?;
        if append {
            match view {
                Some(read) if indexed => format!("{{let suffix = {read}; String::push_str(&mut {place},suffix)}}"),
                Some(read) => format!("String::push_str(&mut {place},{read})"),
                None => format!("{{let text = {arg}; String::push_str(&mut {place},&text)}}"),
            }
        } else if arity == 2 {
            let (second, _, _) = argument(false)?;
            format!("{{let args = ({arg},{second}); {method}(&mut {place},args.0,args.1)}}")
        } else {
            let method = if local && method == "RvList::append" { "Vec::push" } else { method };
            format!("{{let arg = {arg}; {method}(&mut {place},arg)}}")
        }
    };
    Ok(if setup.is_empty() { code } else { format!("{{{setup}{code}}}") })
}

pub(super) enum rv_SpecialCall { v_Sort, v_Table(String), v_Ordinary }

pub(super) fn rv_special_call(target: String, shadowed: impl Fn() -> bool) -> rv_SpecialCall {
    if matches!(target.as_str(), "rv_sorted_by" | "rv_sorted_with") && !shadowed() {
        return rv_SpecialCall::v_Sort;
    }
    if let Some(kind) = target.strip_prefix("rustv_modules::native::rv_table_") {
        return rv_SpecialCall::v_Table(kind.to_owned());
    }
    rv_SpecialCall::v_Ordinary
}

pub(super) enum rv_CallRead { v_Json(String), v_Loop, v_Value }
pub(super) enum rv_CallInputs { v_Read(String, bool), v_Retry, v_Invoke(String, bool, bool) }

pub(super) fn rv_resolved_inputs(
    target: String, setup: bool, typed: bool, omitted: bool, declared: bool, stored: bool,
    complete: bool, cursors: bool, read: impl Fn(rv_CallRead) -> Option<String>,
) -> rv_CallInputs {
    use rv_CallInputs::*;
    if let Some(name) = target.strip_prefix("rustv_modules::json::rv_") {
        if let Some(code) = read(rv_CallRead::v_Json(name.to_owned())) { return v_Read(code, false); }
    }
    let builtin = !setup && !typed && !omitted && !declared;
    if builtin {
        if complete && !cursors {
            if let Some(code) = read(rv_CallRead::v_Loop) { return v_Read(code, true); }
        }
        if let Some(code) = read(rv_CallRead::v_Value) { return v_Read(code, false); }
    }
    if !typed && matches!(target.as_str(),
        "rustv_modules::task::rv_retry" | "rustv_modules::task::rv_retry_until")
    {
        return v_Retry;
    }
    v_Invoke(if complete { rv_loop_target(target) } else { target }, builtin, stored && declared)
}

#[derive(Clone, Copy)]
pub(super) enum rv_Invocation { v_Widen, v_Scalar, v_Plain, v_Direct, v_Indirect }

pub(super) fn rv_finish_invocation(
    target: String, types: String, arguments: String, relay: bool, omitted: bool,
    synchronous: bool, scalar: bool, declared: Option<bool>, library: Option<bool>,
    conversion: Option<((bool, u64), (bool, u64), String)>, prelude: impl Fn() -> bool,
    mut site: impl FnMut(bool) -> Option<u64>,
) -> String {
    use rv_Invocation::*;
    let plain = synchronous || target.starts_with("::");
    let direct = !plain && declared.or(library).unwrap_or_else(prelude);
    let widening = conversion.filter(|&((signed, a), (output, b), _)| {
        if signed == output { a <= b } else { !signed && a < b }
    });
    let entry = if widening.is_some() { v_Widen } else if scalar { v_Scalar }
        else if plain { v_Plain } else if direct { v_Direct } else { v_Indirect };
    let assertion = if matches!(entry, v_Widen | v_Scalar) { None } else { site(true) };
    let location = if matches!(entry, v_Widen | v_Plain) { None } else { site(false) };
    rv_invocation_expression(entry, target, types, arguments, relay, omitted,
        widening.map_or_else(String::new, |(_, _, name)| name), assertion, location)
}

// Stage zero has no generated call planner. Mirror compiler/invocations.rv
// while using the independently checked entry from the Rust seed.
pub(super) fn rv_loop_target(target: String) -> String {
    match target.as_str() {
        "rustv_modules::text::rv_lines" => "rustv_modules::text::rv_iter_lines".into(),
        "rustv_modules::text::rv_codepoints" => "rustv_modules::text::rv_iter_codepoints".into(),
        "rustv_modules::bytes::rv_first_lines" => "rustv_modules::bytes::rv_iter_first_lines".into(),
        "rustv_modules::bytes::rv_line_range" => "rustv_modules::bytes::rv_iter_line_range".into(),
        _ => target,
    }
}

pub(super) fn rv_invocation_expression(
    entry: rv_Invocation, target: String, types: String, arguments: String,
    relay: bool, omitted: bool, widening: String, assertion: Option<u64>, site: Option<u64>,
) -> String {
    use rv_Invocation::*;
    match entry {
        v_Widen => format!("::core::option::Option::Some(<{widening}>::from({arguments}))"),
        v_Scalar => {
            let value = format!("__scalar_{target}{types}({arguments})");
            if let Some(i) = site {
                format!("{{ rustv_std::trace::at(&__RUSTV_SITES[{i}]); {value} }}")
            } else { value }
        }
        _ => {
            let relay = if relay { "__relay_" } else { "" };
            let defaults = if omitted { "__defaults_" } else { "" };
            let mut call = format!("{relay}{defaults}{target}{types}({arguments})");
            if let Some(i) = assertion {
                call = format!("__rustv_assert(__RUSTV_TEST_SITES[{i}], {call})");
            }
            if matches!(entry, v_Plain) { return call; }
            if let Some(i) = site {
                call = format!("rustv_std::trace::located(&__RUSTV_SITES[{i}], {call})");
            }
            if matches!(entry, v_Direct) { format!("{call}.await") }
            else { format!("Box::pin({call}).await") }
        }
    }
}

pub(super) fn rv_error_target(target: String) -> bool {
    matches!(target.as_str(), "rustv_modules::error::rv_here" | "rustv_modules::error::rv_trace")
}

pub(super) fn rv_error_call(index: u64, arguments: String) -> String {
    let site = format!("__RUSTV_ERROR_SITES[{index}]");
    if arguments.is_empty() {
        format!("rustv_modules::error::here({site})")
    } else {
        format!("rustv_modules::error::trace({arguments},{site})")
    }
}

pub(super) fn rv_error_value(index: u64, arguments: String, synchronous: bool) -> String {
    let call = rv_error_call(index, arguments);
    if synchronous { call } else { format!("std::future::ready({call})") }
}

pub(super) fn rv_error_reference(index: u64, arity: u64, synchronous: bool) -> String {
    let args = (0..arity).map(|i| format!("arg{i}")).collect::<Vec<_>>().join(",");
    let call = rv_error_value(index, args.clone(), synchronous);
    format!("|{args}| {call}")
}

// Seed equivalent of compiler/record_fields.rv. Keep one slot for each
// parsed field, then render the constructor and all requested formats.
pub(super) struct rv_RecordSlot {
    pub(super) p_key: String,
    declaration: String,
    parameter: String,
    names: Vec<String>,
    aliases: Vec<String>,
}

pub(super) struct rv_RecordColumn(
    pub(super) String, pub(super) String, pub(super) rv_RecordSlot, pub(super) bool, pub(super) String,
);
pub(super) struct rv_RecordMode(
    pub(super) bool, pub(super) bool, pub(super) bool, pub(super) bool, pub(super) bool, pub(super) bool,
);

pub(super) fn record_definition(
    name: &str, parameters: &super::TypeParameters, traits: &str,
    rv_RecordMode(typed, csv, strict, synchronous, layout, restricted): rv_RecordMode,
    input: Vec<rv_RecordColumn>, expected: Option<&[String]>, defaults: String,
) -> Result<String, String> {
    let declaration = parameters.declaration();
    let applied = parameters.arguments();
    let mut fields = Vec::new();
    let mut args = Vec::new();
    let mut init = Vec::new();
    let mut encoded = Vec::new();
    let mut decoded = Vec::new();
    let mut columns = Vec::new();
    let mut aliases = Vec::new();
    let mut cells = std::collections::BTreeSet::new();
    for rv_RecordColumn(field, ty, slot, omit, fallback) in input {
        fields.push(slot.declaration);
        args.push(slot.parameter);
        init.push(slot.p_key);
        if typed {
            encoded.push((field.clone(), omit));
            decoded.push((field.clone(), slot.names, fallback.clone()));
        }
        if csv {
            cells.insert(ty.clone());
            aliases.extend(slot.aliases);
            columns.push((field, ty, fallback));
        }
    }
    record_finish(name, &init, expected, csv)?;
    let writer = if typed { parameters.record_writer(name, &encoded) } else { String::new() };
    let reader = if typed { parameters.record_reader(name, &decoded, strict) } else { String::new() };
    let schema = if csv {
        let bounds = cells.into_iter().map(|ty| format!("{ty}: rustv_modules::csv::Cell"))
            .collect::<Vec<_>>().join(",");
        let writes = columns.iter().map(|(name, _, _)| {
            format!("rustv_modules::csv::Cell::encode(&self.p_{name})")
        }).collect::<Vec<_>>().join(",");
        let reads = columns.iter().map(|(name, _, fallback)| {
            if fallback.is_empty() {
                format!("p_{name}: row.read()?")
            } else {
                format!("p_{name}: row.read_or({fallback})?")
            }
        }).collect::<Vec<_>>().join(",");
        let columns = columns.into_iter().map(|(field, ty, fallback)| {
            let defaulted = !fallback.is_empty();
            format!("rustv_modules::csv::column::<{ty}>({field:?},{defaulted})")
        }).collect::<Vec<_>>().join(",");
        let mut input = String::new();
        if !aliases.is_empty() {
            input.push_str(&format!(" const ALIASES: &'static [(&'static str,&'static str)] = &[{}];", aliases.join(",")));
        }
        if strict { input.push_str(" const STRICT: bool = true;"); }
        format!("impl{declaration} rustv_modules::csv::Record for rv_{name}{applied} where {bounds} {{ \
            const COLUMNS: &'static [rustv_modules::csv::Column] = &[{columns}];{input} \
            fn csv_fields(&self) -> rustv_modules::csv::Encoded {{ vec![{writes}] }} \
            fn csv_record(mut row: rustv_modules::csv::Decoded) -> std::result::Result<Self,String> {{ Ok(Self {{ {reads} }}) }} }}\n")
    } else {
        String::new()
    };
    let repr = if layout { "#[repr(C)] " } else { "" };
    let attrs = format!("{repr}#[derive({traits})] ");
    let prefix = if synchronous { "" } else { "async " };
    let visibility = if restricted { "pub(crate)" } else { "pub" };
    let record = format!("{attrs}pub struct rv_{name}{declaration} {{ {} }}\n {visibility} {prefix}fn rv_{name}{declaration}({}) -> rv_{name}{applied} {{ rv_{name} {{ {} }} }}\n",
        fields.join(","), args.join(","), init.join(","));
    Ok(record + &writer + &reader + &schema + &defaults)
}

pub(super) fn record_slot(
    field: &str, ty: &str, hidden: bool, typed: bool, csv: bool, aliases: &[String],
) -> Result<rv_RecordSlot, String> {
    let names = if typed { super::record_spellings(field, aliases)? } else { Vec::new() };
    let mut pairs = Vec::new();
    if csv {
        if ["RvArray<", "RvBox<", "RvList<", "RvSet<", "RvMap<", "Option<Option<", "("]
            .iter().any(|prefix| ty.starts_with(prefix))
        {
            return Err(format!("CSV field {field} must be a scalar or optional scalar"));
        }
        pairs.extend(aliases.iter().map(|old| format!("({old},{field:?})")));
    }
    let visibility = if hidden { "pub(crate)" } else { "pub" };
    let key = format!("p_{field}");
    let parameter = format!("{key}: {ty}");
    Ok(rv_RecordSlot {
        p_key: key, declaration: format!("{visibility} {parameter}"), parameter, names, aliases: pairs,
    })
}

pub(super) fn record_finish(
    name: &str, keys: &[String], expected: Option<&[String]>, csv: bool,
) -> Result<(), String> {
    if expected.is_some_and(|order| order != keys) {
        return Err(format!("invalid record field order in {name}"));
    }
    if csv && keys.is_empty() {
        return Err("a CSV record needs at least one column".into());
    }
    Ok(())
}

#[derive(Clone)]
pub(super) enum rv_FunctionKind {
    v_Free,
    v_Host,
    v_Method(String),
    v_Required(String),
    v_Implementation(String),
}

pub(super) struct rv_FunctionSite {
    pub p_owner: Option<String>,
    pub p_target: String,
    pub p_label: String,
    pub p_host: bool,
    pub p_receiver: bool,
}

pub(super) fn rv_function_site(kind: rv_FunctionKind, name: String, tracing: bool) -> rv_FunctionSite {
    use rv_FunctionKind::*;
    let required = matches!(kind, v_Required(_) | v_Implementation(_));
    let host = matches!(kind, v_Host);
    let owner = match kind {
        v_Free | v_Host => None,
        v_Method(ty) | v_Required(ty) | v_Implementation(ty) => Some(ty),
    };
    let target = owner.as_deref().map_or_else(|| format!("rv_{name}"), |ty| format!("@{ty}.{name}"));
    let label = if tracing {
        owner.as_ref().map_or_else(|| name.clone(), |ty| format!("{ty}.{name}"))
    } else { String::new() };
    rv_FunctionSite { p_owner: owner, p_target: target, p_label: label, p_host: host, p_receiver: required }
}

pub(super) enum rv_FunctionFact { v_Send, v_Leaf, v_Scalar, v_Callback }
pub(super) enum rv_FunctionEmission {
    v_Host,
    v_Send(bool),
    v_Declaration,
    v_Full(bool, bool),
    v_Defaults(bool, bool),
}

pub(super) fn rv_function_emission(
    kind: rv_FunctionKind, synchronous: bool, defaults: bool, block: bool,
    fact: impl Fn(rv_FunctionFact) -> bool,
) -> Result<(String, rv_FunctionEmission), String> {
    use rv_FunctionEmission as Body;
    use rv_FunctionFact as Fact;
    use rv_FunctionKind as Kind;
    let host = matches!(kind, Kind::v_Host);
    let member = matches!(kind, Kind::v_Required(_) | Kind::v_Implementation(_));
    let signature = rv_function_signature(host, member, synchronous, defaults)?;
    if host { return Ok((signature, Body::v_Host)); }
    if let Kind::v_Required(_) = kind {
        if !synchronous && fact(Fact::v_Send) { return Ok((signature, Body::v_Send(block))); }
        if !block { return Ok((signature, Body::v_Declaration)); }
    }
    let leaf = !synchronous && matches!(kind, Kind::v_Method(_)) && fact(Fact::v_Leaf);
    Ok((signature, if defaults {
        Body::v_Defaults(leaf, !synchronous && fact(Fact::v_Callback))
    } else {
        Body::v_Full(leaf, fact(Fact::v_Scalar))
    }))
}

pub(super) fn rv_function_rules(
    name: String, method: bool, host: bool, generic: bool, exported: bool,
) -> Result<(), String> {
    if !method {
        if host && name == "main" { return Err("host fn cannot declare main".into()); }
        if matches!(name.as_str(), "list_len" | "is_some" | "is_none" | "is_ok" | "is_err" | "for"
            | "print" | "sleep" | "spawn" | "defer" | "return" | "let" | "if" | "clamp" | "sqrt" | "f32_text")
            || rv_mutation_call(name.clone()).is_some()
        {
            return Err("reserved function name".into());
        }
        if generic && name == "main" { return Err("main cannot have type parameters".into()); }
    }
    if generic && exported { return Err("exported native functions cannot have type parameters".into()); }
    Ok(())
}

pub(super) fn rv_function_hint(synchronous: bool, output: String) -> bool {
    !synchronous && (output.contains("dyn Fn(") || output.contains("rv_"))
}

pub(super) fn rv_function_main(name: String, method: bool, count: u64, output: String) -> Result<(), String> {
    if !method && name == "main" && (count != 0 || !matches!(output.as_str(),
        "()" | "u64" | "std::result::Result<(),String>" | "std::result::Result<u64,String>"))
    {
        return Err("expected fn main()".into());
    }
    Ok(())
}

pub(super) fn rv_function_signature(
    host: bool, member: bool, synchronous: bool, defaults: bool,
) -> Result<String, String> {
    if host {
        if defaults { return Err("host fn cannot declare parameter defaults".into()); }
        return Ok(if synchronous { "pub(crate) fn" } else { "pub(crate) async fn" }.into());
    }
    if member && defaults { return Err("trait methods cannot have parameter defaults".into()); }
    Ok(match (member, synchronous) {
        (true, true) => "fn",
        (true, false) => "async fn",
        (false, true) => "#[inline] pub fn",
        (false, false) => "pub async fn",
    }.into())
}

pub(super) fn rv_host_declaration(
    signature: String, entry: String, output: String, name: String, types: String, args: String, synchronous: bool,
) -> String {
    let wait = if synchronous { "" } else { ".await" };
    format!("{signature} {entry} -> {output} {{ host::rv_{name}{types}({args}){wait} }}\n")
}
