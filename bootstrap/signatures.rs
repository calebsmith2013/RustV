// SPDX-License-Identifier: GPL-3.0-only
//! Collect the argument positions needed to parse forward references.
//! The normal parser reports malformed declarations at their original tokens.

#[derive(Clone, Copy)]
pub(super) struct CallbackSlot {
    pub(super) position: usize,
    pub(super) arity: usize,
    pub(super) writable: bool,
}

pub(super) struct Layout {
    pub(super) count: usize,
    pub(super) names: Vec<String>,
    pub(super) slots: Vec<CallbackSlot>,
}

// The seed mirrors compiler/records.rv. A comma inside a generic or tuple type
// never ends a field. Invalid declarations are diagnosed by the parser.
#[cfg(not(rv_scanner))]
pub(super) fn record_names(record: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    let Some(open) = record.iter().position(|token| token == "(") else { return names };
    let mut depth = 0;
    let mut start = open + 1;
    for (i, token) in record.iter().enumerate().skip(start) {
        match token.as_str() {
            "<" | "(" => depth += 1,
            ">" | ")" if depth > 0 => depth -= 1,
            "," | ")" if depth == 0 => {
                if i > start {
                    names.push(format!("p_{}", record[i - 1]));
                }
                if token == ")" { break; }
                start = i + 1;
            }
            _ => {}
        }
    }
    names
}

#[cfg(rv_scanner)]
pub(super) fn record_names(record: &[String]) -> Vec<String> {
    super::scanner::record_fields(record.to_vec()).unwrap_or_default()
        .into_iter().map(|index| format!("p_{}", record[index])).collect()
}

pub(super) fn discover(words: &[String], mut register: impl FnMut(String, Layout)) {
    let mut input = words;
    while let [keyword, name, open, tail @ ..] = input {
        if keyword != "fn" || !matches!(open.as_str(), "(" | "<") {
            input = &input[1..];
            continue;
        }
        let end = tail
            .iter()
            .position(|t| matches!(t.as_str(), "{" | "}" | ";"))
            .unwrap_or(tail.len());
        let (header, rest) = tail.split_at(end);
        input = rest;
        // Skip the type parameters and their bounds before counting slots.
        let header = if open == "<" {
            let Some(index) = header.iter().position(|word| word == "(") else {
                continue;
            };
            &header[index + 1..]
        } else {
            header
        };
        #[cfg(rv_scanner)]
        let mut shape = super::scanner::signature_layout(header);
        #[cfg(not(rv_scanner))]
        let mut shape = layout(header);
        debug_assert!(shape.slots.iter().all(|slot| slot.position < shape.count));
        for parameter in &mut shape.names {
            // A parameter shadowing an item in its module was qualified
            // together with its local uses. Callers use its original name.
            if parameter.starts_with("__rv_local_") {
                if let Some((_, local)) = super::modules::display(parameter.clone()).split_once('.') {
                    *parameter = local.to_owned();
                }
            }
        }
        register(format!("rv_{name}"), shape);
    }
}

#[cfg(not(rv_scanner))]
fn layout(header: &[String]) -> Layout {
    let mut result = Layout {
        count: 0,
        names: Vec::new(),
        slots: Vec::new(),
    };
    let mut words = header.iter().map(String::as_str).peekable();
    let mut nested = 0;
    let mut callback = None;
    let mut first = true;
    while let Some(word) = words.next() {
        if nested == 0 && callback.is_none() && !first && matches!(word, "," | ")") {
            result.names.push(header[header.len() - words.len() - 2].clone());
        }
        match word {
            "<" => nested += 1,
            "(" if nested != 0 => nested += 1,
            ">" | ")" if nested != 0 => nested -= 1,
            _ if nested != 0 => {}
            ")" => {
                let Some(slot) = callback.take() else { break };
                result.slots.push(slot);
                first = false;
            }
            "," => first = true,
            "(" if !first => nested += 1,
            _ if first => {
                if word == "(" { nested += 1; }
                first = false;
                if let Some(slot) = callback.as_mut() {
                    slot.arity += 1;
                } else {
                    result.count += 1;
                    let writable = word == "mut";
                    let function = word == "fn" || writable && words.next_if_eq(&"fn").is_some();
                    if function && words.next_if_eq(&"(").is_some() {
                        callback = Some(CallbackSlot {
                            position: result.count - 1,
                            arity: 0,
                            writable,
                        });
                        first = true;
                    }
                }
            }
            _ => {}
        }
    }
    result
}
