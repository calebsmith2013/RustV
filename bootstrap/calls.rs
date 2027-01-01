// SPDX-License-Identifier: GPL-3.0-only
//! Select direct awaits for small, bounded call trees across source files.
use std::collections::HashMap;
use std::sync::Arc;

pub(super) fn leaf_method(words: &[String], owner: usize, first: usize, end: usize) -> bool {
    let scalar = |token: &str| matches!(token,
        "int" | "i64" | "i32" | "u32" | "i16" | "u16" | "i8" | "u8" | "f32" | "f64" | "bool");
    if owner == 0 || owner >= first || first >= end || end >= words.len() ||
        end - first < 8 || end - first >= 128 ||
        words[owner - 1] != "impl" || words[owner + 1] != "{" ||
        words[first + 2] != "(" || words[first + 3] != "self" ||
        words[end - 4..end - 1] != [")", "-", ">"] || !scalar(&words[end - 1]) || words[end] != "{" {
        return false;
    }
    for at in first + 4..words.len().min(first + 128) {
        if at == end { continue; }
        match words[at].as_str() {
            "}" => return at > end,
            "{" | "(" | "spawn" | "@{" | "fn" | "for" | "defer" | "|" | "||" => return false,
            "," if at < end && !scalar(&words[at + 1]) => return false,
            _ => {}
        }
    }
    false
}

pub(super) fn leaf_definition(name: &str, entry: &str, output: &str, inputs: &[String], body: &str) -> String {
    let args = inputs.iter().map(|p| p.split(": ").next().unwrap()).collect::<Vec<_>>().join(",");
    let params = inputs.join(",");
    format!("#[inline] #[doc(hidden)] pub fn __scalar_rv_{name}(self,{params}) -> {output} {body}\n\
        pub async fn {entry} -> {output} {{ self.__scalar_rv_{name}({args}) }}\n")
}

#[derive(Default)]
pub(super) struct Body {
    pub size: u64,
    pub callees: Vec<u64>,
    pub scalar: bool,
}

// A size of zero keeps the indirection. Charge each use separately to
// bound branching as well as depth, even on a dense acyclic graph.
pub(super) fn direct_calls(bodies: Vec<Body>) -> Vec<(u64, bool)> {
    let mut costs = vec![(0, false); bodies.len()];
    for _ in 0..4 {
        costs = bodies
            .iter()
            .map(|body| {
                if body.size == 0 || body.size > 256 {
                    return (0, false);
                }
                let mut cost = body.size;
                let mut scalar = body.scalar;
                for &callee in &body.callees {
                    if callee >= costs.len() as u64 {
                        return (0, false);
                    }
                    let (child, immediate) = costs[callee as usize];
                    scalar &= immediate;
                    if child == 0 || child > 256 - cost {
                        return (0, false);
                    }
                    cost += child;
                }
                (cost, cost != 0 && scalar)
            })
            .collect();
    }
    costs
}

// Summarize only forms whose calls we can resolve unambiguously. The
// declaration pass has already bound local module names. Never assume a
// builtin is pure by spelling, since user declarations can shadow it.
pub(super) fn body(
    files: &[Arc<Vec<String>>],
    start: Option<(usize, usize)>,
    names: &HashMap<&str, u64>,
    scalar: bool,
    record_method: impl Fn(usize, &str) -> bool,
) -> Body {
    let Some((file, pos)) = start else {
        return Body::default();
    };
    let words = &files[file];
    let mut body = call_body(words, pos, scalar, |i| {
        names.get(format!("rv_{}", words[i]).as_str()).copied()
    });
    if scalar && body.size == 0 {
        if let Some((owner, method, size)) = record_projection(&words[pos..]) {
            if let Some(&index) = names.get(super::methods::key(owner, method).as_str()) {
                if record_method(index as usize, &format!("rv_{owner}")) {
                    body = Body { size, scalar, callees: vec![] };
                }
            }
        }
    }
    body
}

fn record_projection(words: &[String]) -> Option<(&str, &str, u64)> {
    let words = &words[..words.len().min(128)];
    let start = if words.get(1)? == "return" { 2 } else { 1 };
    if words.first()? != "{" || words.get(start + 1)? != "(" { return None; }
    let mut at = start + 2;
    let mut method = None;
    while let Some(token) = words.get(at) {
        match token.as_str() {
            "(" | "{" | "}" | "@{" | "spawn" | "fn" | "for" | "defer" | "|" | "||" => return None,
            ")" => {
                if let Some(name) = method {
                    at += 1;
                    if words.get(at)? == ";" { at += 1; }
                    return (words.get(at)? == "}").then_some((&words[start], name, at as u64 + 1));
                }
                if words.get(at + 1)? != "." || words.get(at + 3)? != "(" { return None; }
                method = Some(words[at + 2].as_str());
                at += 3;
            }
            _ => {}
        }
        at += 1;
    }
    None
}

fn call_body(
    words: &Arc<Vec<String>>,
    first: usize,
    scalar: bool,
    lookup: impl Fn(usize) -> Option<u64>,
) -> Body {
    let words = &words[first..];
    if !words.first().is_some_and(|word| word == "{") {
        return Body::default();
    }
    let mut depth = 0;
    let mut callees = vec![];
    for (i, token) in words.iter().take(128).enumerate() {
        match token.as_str() {
            "{" => depth += 1,
            "}" if depth == 1 => {
                return Body {
                    size: i as u64 + 1,
                    callees,
                    scalar,
                }
            }
            "}" => depth -= 1,
            "spawn" | "@{" | "for" | "fn" => break,
            "(" => {
                if i > 1 && matches!(words[i - 2].as_str(), "." | "::") {
                    break;
                }
                let before = words[i - 1].as_str();
                if matches!(
                    before,
                    "(" | "["
                        | "{"
                        | ","
                        | "="
                        | ";"
                        | "!"
                        | "~"
                        | "&&"
                        | "||"
                        | "^"
                        | "&"
                        | "|"
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "=="
                        | "!="
                        | "<="
                        | ">="
                        | "<<"
                        | "+="
                        | "-="
                        | "*="
                        | "/="
                        | "%="
                        | "return"
                        | "if"
                        | "while"
                        | "match"
                        | "break"
                        | "some"
                        | "none"
                        | "ok"
                        | "err"
                ) {
                    continue;
                }
                let Some(callee) = lookup(first + i - 1) else {
                    break;
                };
                callees.push(callee);
            }
            _ => (),
        }
    }
    Body::default()
}

// The caller keeps the single copy of the instrumented function body.
pub(super) fn scalar_wrapper(
    signature: &str, entry: &str, result: &str, target: &str, types: &str, names: &[String],
) -> String {
    let args = names.iter().map(|name| format!("p_{name}")).collect::<Vec<_>>().join(",");
    let forward = entry.replace("mut p_", "p_");
    format!("{signature} {forward} -> {result} {{ __scalar_{target}{types}({args}) }}\n")
}

// The seed uses two iterative graph walks. The RustV pass finds
// components in one traversal, with the same ordering of flags.
pub(super) fn callback_cycles(edges: Vec<Vec<u64>>) -> Vec<bool> {
    let n = edges.len();
    let mut back = vec![Vec::new(); n];
    let mut result = vec![false; n];
    for (i, children) in edges.iter().enumerate() {
        for &child in children {
            if child < n as u64 {
                back[child as usize].push(i);
                result[i] |= i as u64 == child;
            }
        }
    }
    let mut seen = vec![false; n];
    let mut order = Vec::new();
    for root in 0..n {
        let mut stack = vec![(root, false)];
        while let Some((v, finished)) = stack.pop() {
            if finished {
                order.push(v);
            } else if !std::mem::replace(&mut seen[v], true) {
                stack.push((v, true));
                for &w in &edges[v] {
                    if w < n as u64 { stack.push((w as usize, false)); }
                }
            }
        }
    }
    while let Some(root) = order.pop() {
        let mut stack = vec![root];
        while let Some(v) = stack.pop() {
            if !std::mem::replace(&mut seen[v], false) { continue; }
            if v != root {
                result[root] = true;
                result[v] = true;
            }
            stack.extend(back[v].iter().copied());
        }
    }
    result
}

pub(super) fn callback_edges(
    words: &Arc<Vec<String>>, body: usize, lookup: impl Fn(usize) -> Option<u64>,
) -> Vec<u64> {
    if !words.get(body).is_some_and(|s| s == "{") { return Vec::new(); }
    let mut level = 1;
    let mut calls = Vec::new();
    for i in body + 1..words.len() {
        match words[i].as_str() {
            "{" | "@{" => level += 1,
            "}" | "@}" => {
                level -= 1;
                if level == 0 { break; }
            }
            "(" | ":" if i > body + 1 && words[i-2] != "." => {
                if words[i] == ":" && !words.get(i+1).is_some_and(|s| s == ":") { continue; }
                if i > body + 2 && words[i-2] == ":" && words[i-3] == ":" { continue; }
                if let Some(index) = lookup(i - 1) { calls.push(index); }
            }
            _ => {}
        }
    }
    calls
}
