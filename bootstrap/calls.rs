// SPDX-License-Identifier: GPL-3.0-only
//! Select direct awaits for small, bounded call trees across source files.
use super::constants::Source;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Body {
    pub size: u64,
    pub callees: Vec<u64>,
    pub scalar: bool,
}

#[cfg(rv_scanner)]
pub(super) use super::scanner::direct_calls;

// A size of zero keeps the indirection. Charge each use separately to
// bound branching as well as depth, even on a dense acyclic graph.
#[cfg(not(rv_scanner))]
pub(super) fn direct_calls(bodies: Vec<Body>) -> Vec<(u64, bool)> {
    let mut costs = vec![(0, false); bodies.len()];
    for _ in 0..4 {
        costs = bodies
            .iter()
            .map(|body| {
                let mut cost = body.size;
                let mut scalar = body.scalar;
                for &callee in &body.callees {
                    let (child, immediate) = costs[callee as usize];
                    scalar &= immediate;
                    if child == 0 || cost + child > 256 {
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
    files: &[Source],
    start: Option<(usize, usize)>,
    names: &HashMap<&str, u64>,
    scalar: bool,
) -> Body {
    let Some((file, pos)) = start else {
        return Body::default();
    };
    let words = &files[file].words[pos..];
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
                let before = words[i - 1].as_str();
                if matches!(
                    before,
                    "(" | "["
                        | "{"
                        | ","
                        | "="
                        | ";"
                        | "!"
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
                ) {
                    continue;
                }
                // Skip qualified, indirect and explicit generic calls.
                if i < 2 || matches!(words[i - 2].as_str(), "." | "::") {
                    break;
                }
                let Some(&callee) = names.get(format!("rv_{before}").as_str()) else {
                    break;
                };
                callees.push(callee);
            }
            _ => (),
        }
    }
    Body::default()
}
