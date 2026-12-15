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
    pub(super) defaults: Vec<usize>,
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
        let mut parens = usize::from(open == "(");
        let end = tail.iter().position(|t| {
            match t.as_str() {
                "(" => parens += 1,
                ")" => parens = parens.saturating_sub(1),
                "{" | "}" | ";" if parens == 0 => return true,
                _ => (),
            }
            false
        }).unwrap_or(tail.len());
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

// Default expressions can contain argument lists, branches and generics.
// The seed and editor use this walk. RustV implements it in compiler/types.rv.
fn default_end(words: &[String], start: usize) -> usize {
    let mut depth = 0usize;
    let mut types = 0usize;
    for (pos, token) in words.iter().enumerate().skip(start) {
        match token.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth == 0 => return pos,
            ")" | "]" | "}" => depth -= 1,
            _ if depth != 0 => (),
            "<" if pos > start && (types > 0 || matches!(words[pos - 1].as_str(), ":" | "list" | "map" | "set")) => types += 1,
            ">" => types = types.saturating_sub(1),
            "," if types == 0 => return pos,
            _ => (),
        }
    }
    words.len()
}

pub(super) struct Parameter {
    pub(super) start: usize,
    pub(super) name: usize,
    pub(super) end: usize,
}

// Keep source ranges for navigation, including on incomplete input. A label
// refers to the parameter name, never to the final token of a default.
pub(super) fn parameters(words: &[String], open: usize, close: usize) -> Vec<Parameter> {
    let mut ranges = Vec::new();
    let mut first = open + 1;
    let mut depth = 0usize;
    let mut i = first;
    while i <= close {
        if i == close || depth == 0 && matches!(words[i].as_str(), "," | "=") {
            let end = if i < close && words[i] == "=" {
                default_end(&words[..close], i + 1)
            } else { i };
            if i > first {
                ranges.push(Parameter { start: first, name: i - 1, end });
            }
            first = end + 1;
            i = first;
        } else {
            match words[i].as_str() {
                "<" | "(" => depth += 1,
                ">" if words[i - 1] != "-" => depth = depth.saturating_sub(1),
                ")" => depth = depth.saturating_sub(1),
                _ => (),
            }
            i += 1;
        }
    }
    ranges
}

#[cfg(not(rv_scanner))]
fn layout(header: &[String]) -> Layout {
    let mut result = Layout {
        count: 0,
        names: Vec::new(),
        slots: Vec::new(),
        defaults: Vec::new(),
    };
    let mut words = header.iter().map(String::as_str).peekable();
    let mut nested = 0;
    let mut callback = None;
    let mut first = true;
    while let Some(word) = words.next() {
        if nested == 0 && callback.is_none() && !first && word == "=" {
            let start = header.len() - words.len();
            result.names.push(header[start - 2].clone());
            result.defaults.push(result.count - 1);
            for _ in start..default_end(header, start) {
                words.next();
            }
            first = true;
            continue;
        }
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
