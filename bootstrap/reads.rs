// SPDX-License-Identifier: GPL-3.0-only
//! Lower read-only library calls after the ordinary argument and type checks.
//! Each optimization must accept all operands together. If one operand can
//! change another, preserve the original calls and their value snapshots.
use super::super::inference::Graph;
use super::{integer_literal, Scope};

pub(super) struct Reads<'a> {
    pub scope: &'a Scope,
    pub graph: &'a Graph,
}

#[cfg(not(rv_scanner))]
impl Reads<'_> {
    // Only a complete loop over immutable text can keep a borrow alive
    // across the body. A mutable source needs its original snapshot even
    // if the first write occurs in a callback or after an early continue.
    pub(super) fn text_loop(&self, target: &str, words: &[String]) -> Option<String> {
        let iterator = match target {
            "rustv_modules::text::rv_codepoints" | "rustv_modules::text::rv_iter_codepoints" => {
                "chars().map(u64::from)"
            }
            "rustv_modules::text::rv_lines" | "rustv_modules::text::rv_iter_lines" => {
                "lines().map(str::to_owned)"
            }
            "rustv_modules::text::rv_iter_words" => "split_whitespace().map(str::to_owned)",
            _ => return None,
        };
        if !matches!(self.scope.bindings.get(words.first()?), Some(super::Binding::v_Immutable)) {
            return None;
        }
        let place = self.scope.simple_place(words)?;
        Some(format!("String::as_str(&{place}).{iterator}"))
    }

    pub(super) fn text_slice(&self, source: &[String], first: &[String], last: &[String]) -> Option<String> {
        if (!first.is_empty() && !self.scope.pure_offset(first))
            || (!last.is_empty() && !self.scope.pure_offset(last))
        {
            return None;
        }
        self.text_piece(source)
    }

    // A known list may be inspected in place. Reuse the normal checked
    // index operation and evaluate it once, in source order. A slice or
    // an unknown receiver (including a native view) needs ordinary lowering.
    fn reference(&self, words: &[String]) -> Option<String> {
        let (name, rest) = words.split_first()?;
        if !self.scope.bindings.contains_key(name) {
            return None;
        }
        let place = self.scope.place(name);
        if rest.first().is_none_or(|word| word != "[") {
            return Scope::field_path(format!("&{place}"), rest);
        }
        let ty = *self.scope.bindings.ty(name)?;
        if self.graph.parts(ty)?.0 != "list" {
            return None;
        }
        let end = rest.iter().position(|s| s == "]")?;
        let index = match &rest[1..end] {
            [literal] if literal.as_bytes().first().is_some_and(u8::is_ascii_digit) => {
                integer_literal(literal, false).ok()?
            }
            offset => self.scope.simple_place(offset)?,
        };
        let fields = &rest[end + 1..];
        let read = self.scope.list_read(name, &place, &index);
        if fields.is_empty() || matches!(fields, [word] if word == ",") {
            return Some(read);
        }
        Scope::field_path(format!("&{read}"), fields)
    }

    // A JSON value owns its whole tree. Read simple bindings in place and
    // clone only the selected result. An expression for either argument
    // can change the other one, so it keeps the usual value-call order.
    pub(super) fn json_read(
        &self,
        operation: &str,
        words: &[String],
        count: usize,
    ) -> Option<String> {
        const VALUE: &str = "rustv_modules::json::Value";
        if count == 1 {
            let place = self.reference(words)?;
            let conversion = match operation {
                "int" => "as_u64",
                "real" => "as_f64",
                "bool" => "as_bool",
                "is_i64" => "is_i64",
                "is_null" => "is_null",
                "text" => return Some(format!("{VALUE}::as_str({place}).map(str::to_owned)")),
                _ => return None,
            };
            return Some(format!("{VALUE}::{conversion}({place})"));
        }
        if count != 2 || !matches!(operation, "get" | "pointer") {
            return None;
        }
        let comma = words.iter().position(|word| word == ",")?;
        let place = self.reference(&words[..comma])?;
        let key = match &words[comma + 1..] {
            [key @ .., comma] if comma == "," => key,
            key => key,
        };
        let key = match key {
            [word] if word.starts_with('"') => word.clone(),
            _ => format!("String::as_str({})", self.reference(key)?),
        };
        Some(format!("{VALUE}::{operation}({place}, {key}).cloned()"))
    }

    pub(super) fn text_piece(&self, words: &[String]) -> Option<String> {
        if let [word] = words {
            if word.starts_with('"') {
                return Some(word.clone());
            }
        }
        Some(format!("String::as_str({})", self.reference(words)?))
    }

    // The runtime joins a slice. A literal list of simple reads can form
    // a slice of borrowed strings directly. Keep large lists on the heap.
    fn text_join(&self, words: &[String]) -> Option<String> {
        let words = match words {
            [body @ .., comma] if comma == "," => body,
            _ => words,
        };
        let inline = words.first()? == "[";
        let offset = if inline {
            // Look past simple indexed pieces, including the last one.
            let mut depth = 0usize;
            words.iter().position(|w| {
                match w.as_str() {
                    "[" => depth += 1,
                    "]" => depth -= 1,
                    _ => {}
                }
                depth == 0
            })? + 1
        } else {
            words.iter().position(|w| w == ",")?
        };
        let (items, rest) = words.split_at(offset);
        let (comma, separator) = rest.split_first()?;
        if comma != "," {
            return None;
        }
        let separator = self.text_piece(separator)?;
        if !inline {
            let list = self.reference(items)?;
            return Some(format!(
                "RvList::<String>::as_slice({list}).join({separator})"
            ));
        }
        let inner = match items {
            [_, body @ .., comma, _] if comma == "," => body,
            [_, body @ .., _] => body,
            _ => return None,
        };
        let mut pieces = Vec::new();
        for piece in inner.split(|word| word == ",") {
            if pieces.len() >= 64 {
                return None;
            }
            pieces.push(self.text_piece(piece)?);
        }
        Some(format!("[{}].join({separator})", pieces.join(",")))
    }

    // Borrow an SDK input only if the other argument cannot mutate it.
    // A call or block may change the binding before the read takes place,
    // and must still receive an independent snapshot in source order.
    // Preserve the checked argument types. In particular, len() alone
    // also accepts vectors, and contains() can select non-text patterns.
    fn buffer_read(&self, target: &str, words: &[String]) -> Option<String> {
        let words = match words {
            [body @ .., comma] if comma == "," => body,
            _ => words,
        };
        let bytes = target.starts_with("rustv_modules::bytes::");
        let piece = |input: &[String]| {
            if bytes {
                Some(format!(
                    "std::sync::Arc::<[u8]>::as_ref({})",
                    self.reference(input)?
                ))
            } else {
                self.text_piece(input)
            }
        };
        let mut parts = words.split(|token| token == ",");
        let input = piece(parts.next()?)?;
        let operation = target.rsplit("::").next()?;
        let suffix = match operation {
            "rv_len" | "rv_byte_len" => String::from("len() as u64"),
            "rv_char_count" => String::from("chars().count() as u64"),
            "rv_ascii_digits" => String::from("bytes().all(|b| b.is_ascii_digit())"),
            "rv_ascii_hex" => String::from("bytes().all(|b| b.is_ascii_hexdigit())"),
            "rv_text_contains" => format!("contains({})", piece(parts.next()?)?),
            "rv_starts_with" => format!("starts_with({})", piece(parts.next()?)?),
            "rv_ends_with" => format!("ends_with({})", piece(parts.next()?)?),
            _ => return None,
        };
        if parts.next().is_some() {
            return None;
        }
        Some(format!("({input}.{suffix})"))
    }

    pub(super) fn value_read(
        &self,
        target: &str,
        words: &[String],
        args: &[String],
    ) -> Option<String> {
        let by_index = match (target, args.len()) {
            ("rv_list_len", 1) => {
                let place = self.scope.simple_place(words)?;
                let method = if self.scope.local_list(&words[0]) { "Vec::len" } else { "RvList::len" };
                return Some(format!("({method}(&{place}) as u64)"));
            }
            ("rv_is_some" | "rv_is_none" | "rv_is_ok" | "rv_is_err", 1) => {
                let place = self.scope.simple_place(words)?;
                let kind = if matches!(target, "rv_is_some" | "rv_is_none") {
                    "::core::option::Option"
                } else {
                    "::core::result::Result"
                };
                return Some(format!("{kind}::{}(&{place})", &target[3..]));
            }
            // Integer conversions cannot suspend. Keep the typed runtime
            // entry points and borrow simple text for a direct parse.
            ("rv_int_text" | "rv_i64_text", 1) => {
                return Some(format!("RvRead::{target}({})", args[0]));
            }
            ("rv_parse_int" | "rv_parse_i64", 1) => {
                let text = self.text_piece(words)
                    .unwrap_or_else(|| format!("String::as_str(&({}))", args[0]));
                return Some(format!("RvRead::{target}({text})"));
            }
            ("rv_text_join", 2) => return self.text_join(words),
            ("rustv_modules::encoding::rv_bytes", 1) => {
                let source = match words {
                    [body @ .., comma] if comma == "," => body,
                    _ => words,
                };
                if let Some(input) = self.text_piece(source) {
                    return Some(format!("std::sync::Arc::<[u8]>::from(str::as_bytes({input}))"));
                }
                return (!args[0].is_empty()).then(|| {
                    format!("std::sync::Arc::<[u8]>::from(String::as_bytes(&({})))",args[0])
                });
            }
            ("rustv_modules::text::rv_byte_len", 1) => {
                return self.buffer_read(target, words)
                    .or_else(|| (!args[0].is_empty()).then(|| format!("(String::len(&({})) as u64)", args[0])));
            }
            (
                "rustv_modules::text::rv_char_count"
                | "rustv_modules::text::rv_ascii_digits"
                | "rustv_modules::text::rv_ascii_hex"
                | "rustv_modules::bytes::rv_len",
                1,
            )
            | (
                "rustv_modules::text::rv_starts_with"
                | "rustv_modules::text::rv_ends_with"
                | "rustv_modules::bytes::rv_starts_with"
                | "rustv_modules::bytes::rv_ends_with"
                | "rv_text_contains",
                2,
            ) => return self.buffer_read(target, words),
            ("rustv_modules::text::rv_view_len", 1) => {
                let first = self.reference(words)?;
                return Some(format!("rustv_modules::text::View::byte_len({first})"));
            }
            ("rv_list_first" | "rv_list_last" | "rv_map_len" | "rv_set_len", 1) => {
                let first = self.reference(words)?;
                return Some(format!("RvRead::{target}({first})"));
            }
            ("rustv_modules::text::rv_view_byte" | "rustv_modules::text::rv_view_scalar", 2)
            | ("rv_list_get" | "rv_byte_at" | "rv_text_byte_at" | "rv_whitespace_width", 2) => true,
            ("rv_list_contains" | "rv_set_contains" | "rv_map_contains" | "rv_map_get", 2) => false,
            _ => return None,
        };
        let comma = words.iter().position(|word| word == ",")?;
        let receiver = &words[..comma];
        // Pin the list element to String before coercing it to &str. Older
        // rustc versions otherwise infer RvList<str> from rv_text_byte_at.
        let first = if target == "rv_text_byte_at"
            && (receiver.last().is_some_and(|w| w == "]")
                || matches!(receiver, [word] if word.starts_with('"')))
        {
            self.text_piece(receiver)?
        } else {
            self.reference(receiver)?
        };
        let key = match &words[comma + 1..] {
            [key @ .., last] if last == "," => key,
            key => key,
        };
        let numeric = |s: &String| s.as_bytes().first().is_some_and(u8::is_ascii_digit);
        let second = if by_index {
            if !self.scope.pure_offset(key) {
                return None;
            }
            args[1].clone()
        } else if matches!(key, [word] if numeric(word) || word.starts_with('"')
            || matches!(word.as_str(), "true" | "false"))
        {
            format!("&{}", args[1])
        } else {
            self.reference(key)?
        };
        let reader = match target {
            "rustv_modules::text::rv_view_byte" => "rustv_modules::text::View::read_byte",
            "rustv_modules::text::rv_view_scalar" => "rustv_modules::text::View::read_scalar",
            _ => return Some(format!("RvRead::{target}({first},{second})")),
        };
        Some(format!("{reader}({first},{second})"))
    }
}

// Keep the Rust implementation available only in the independent seed.
// Later stages supply resolved local bindings, types and literal spellings
// to the same RustV code in the driver and browser frontend.
#[cfg(rv_scanner)]
use super::super::scanner::{self, rv_ReadOp as Op, rv_ReadToken as Token, RvList};

#[cfg(rv_scanner)]
pub(super) fn tokens(scope: &Scope, graph: Option<&Graph>, words: &[String]) -> RvList<Token> {
    RvList::new(words.iter().enumerate().map(|(i, word)| {
        let binding = scope.bindings.get(word);
        let part = |offset: usize| words.get(i + offset).map(String::as_str);
        let indexed = binding.is_some() && part(1) == Some("[") && graph.is_some_and(|graph| {
            scope.bindings.ty(word).and_then(|id| graph.parts(*id)).is_some_and(|(name, _)| name == "list")
        });
        let number = i > 0 && words[i - 1] == "[" && part(1) == Some("]")
            && word.as_bytes().first().is_some_and(u8::is_ascii_digit);
        Token {
            p_word: word.clone(),
            p_place: if binding.is_some() { scope.place(word) } else { String::new() },
            p_immutable: matches!(binding, Some(super::Binding::v_Immutable)),
            p_indexed: indexed,
            p_local: matches!(binding, Some(super::Binding::v_LocalList(_))),
            p_integer: if number { integer_literal(word, false).unwrap_or_default() } else { String::new() },
        }
    }).collect())
}

#[cfg(rv_scanner)]
impl Reads<'_> {
    pub(super) fn text_slice(&self, source: &[String], first: &[String], last: &[String]) -> Option<String> {
        scanner::rv_read_slice(self.source(source), self.source(first), self.source(last))
    }

    fn source(&self, words: &[String]) -> RvList<Token> {
        tokens(self.scope, Some(self.graph), words)
    }

    pub(super) fn text_loop(&self, target: &str, words: &[String]) -> Option<String> {
        scanner::rv_read_text_loop(target.to_owned(), self.source(words))
    }

    pub(super) fn json_read(&self, op: &str, words: &[String], count: usize) -> Option<String> {
        scanner::rv_read_json(op.to_owned(), self.source(words), count as u64)
    }

    pub(super) fn text_piece(&self, words: &[String]) -> Option<String> {
        scanner::rv_read_text(self.source(words), 0, words.len() as u64)
    }

    pub(super) fn value_read(&self, target: &str, words: &[String], args: &[String]) -> Option<String> {
        let op = scanner::rv_read_operation(target.to_owned(), args.len() as u64);
        if matches!(op, Op::v_Pass) { return None; }
        let argument = args.last().cloned().unwrap_or_default();
        scanner::rv_read_value(op, target.to_owned(), self.source(words), argument)
    }
}
