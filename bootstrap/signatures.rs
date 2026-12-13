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
    pub(super) slots: Vec<CallbackSlot>,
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
        let shape = super::scanner::signature_layout(header);
        #[cfg(not(rv_scanner))]
        let shape = layout(header);
        register(format!("rv_{name}"), shape);
    }
}

#[cfg(not(rv_scanner))]
fn layout(header: &[String]) -> Layout {
    let mut result = Layout {
        count: 0,
        slots: Vec::new(),
    };
    let mut words = header.iter().map(String::as_str).peekable();
    let mut angle = 0;
    let mut callback = None;
    let mut first = true;
    while let Some(word) = words.next() {
        match word {
            "<" => angle += 1,
            ">" if angle != 0 => angle -= 1,
            _ if angle != 0 => {}
            ")" => {
                let Some(slot) = callback.take() else { break };
                result.slots.push(slot);
                first = false;
            }
            "," => first = true,
            _ if first => {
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
