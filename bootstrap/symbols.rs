// SPDX-License-Identifier: GPL-3.0-only
//! File-level declarations and their enclosing implementation, indexed by
//! token position. The seed stays independent of all generated RustV sources.

pub(super) struct Variant {
    pub name: usize,
    pub close: usize,
}

pub(super) struct Symbol {
    pub(super) first: usize,
    pub(super) owner: usize,
    pub(super) end: usize,
    pub(super) variants: Vec<Variant>,
}

#[cfg(rv_scanner)]
pub(super) use super::scanner::source_symbols;

#[cfg(not(rv_scanner))]
pub(super) fn header_end(words: &[String], start: usize) -> usize {
    let mut parens = 0usize;
    for (pos, token) in words.iter().enumerate().skip(start) {
        match token.as_str() {
            "(" => parens += 1,
            ")" => parens = parens.saturating_sub(1),
            "{" | "}" | ";" if parens == 0 => return pos,
            _ => (),
        }
    }
    words.len()
}

#[cfg(not(rv_scanner))]
fn implementation_owner(words: &[String], mut pos: usize, end: usize) -> usize {
    if pos < end && words[pos] == "<" {
        let mut depth = 1;
        pos += 1;
        while pos < end && depth != 0 {
            match words[pos].as_str() {
                "<" => depth += 1,
                ">" => depth -= 1,
                _ => (),
            }
            pos += 1;
        }
    }
    if pos + 4 < end && words[pos + 1] == "." && words[pos + 3] == "for" {
        pos + 4
    } else if pos + 2 < end && words[pos + 1] == "for" {
        pos + 2
    } else if pos < end {
        pos
    } else {
        0
    }
}

#[cfg(not(rv_scanner))]
fn variant_spans(words: &[String], open: usize) -> Vec<Variant> {
    let mut spans = Vec::new();
    let mut pos = open + 1;
    while pos < words.len() && words[pos] != "}" {
        let name = pos;
        pos += 1;
        let mut close = name;
        if words.get(pos).is_some_and(|t| t == "{" || t == "(") {
            pos += 1;
            let mut depth = 1;
            while let Some(word) = words.get(pos) {
                match word.as_str() {
                    "{" | "(" => depth += 1,
                    "}" | ")" => depth -= 1,
                    _ => (),
                }
                if depth == 0 {
                    break;
                }
                pos += 1;
            }
            close = pos;
            if pos < words.len() {
                pos += 1;
            }
        }
        spans.push(Variant { name, close });
        if words.get(pos).is_none_or(|word| word != ",") {
            break;
        }
        pos += 1;
    }
    spans
}

#[cfg(not(rv_scanner))]
pub(super) fn source_symbols(words: &mut Vec<String>) -> Vec<Symbol> {
    let mut result = Vec::new();
    let mut pos = 0;
    let mut owner = 0;
    let mut depth = 0usize;
    while pos < words.len() {
        match words[pos].as_str() {
            "}" if depth == 0 => owner = 0,
            "}" => depth -= 1,
            "{" => depth += 1,
            _ if depth != 0 || pos + 1 >= words.len() => (),
            "impl" | "trait" => {
                let end = header_end(words, pos + 1);
                if words.get(end).is_some_and(|t| t == "{") {
                    owner = implementation_owner(words, pos + 1, end);
                    if owner != 0 {
                        result.push(Symbol {
                            first: pos,
                            owner,
                            end,
                            variants: vec![],
                        });
                    }
                    pos = end;
                }
            }
            "fn" | "struct" | "enum" | "type" => {
                let end = header_end(words, pos + 2);
                let variants = if words[pos] == "enum" && words.get(end).is_some_and(|t| t == "{") {
                    variant_spans(words, end)
                } else {
                    vec![]
                };
                result.push(Symbol {
                    first: pos,
                    owner,
                    end,
                    variants,
                });
                pos = end;
                continue;
            }
            _ => (),
        }
        pos += 1;
    }
    result
}
