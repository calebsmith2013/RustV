// SPDX-License-Identifier: GPL-3.0-only
//! Array dimensions are integer arguments, not types. Resolve them before
//! declaration discovery so aliases, calls and the checker share one shape.
//! Only a declared length slot may introduce a numeric argument to a user type.
use super::constants::{array_length, Failure, Source, Values};
use super::{generics, signatures, symbols};
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Default)]
pub(super) struct Index {
    scopes: Vec<Vec<(Range<usize>, String)>>,
    types: BTreeMap<String, usize>,
}

impl Index {
    pub(super) fn read(files: &mut [Source]) -> Result<Self, Failure> {
        let mut index = Self::default();
        for (file, src) in files.iter_mut().enumerate() {
            let mut scopes = Vec::new();
            if src.words.iter().any(|s| s == "const") {
                let symbols = symbols::source_symbols(&mut src.words);
                let words = &src.words;
                for item in symbols {
                    let kind = words[item.first].as_str();
                    let open = item.first + if kind == "impl" { 1 } else { 2 };
                    if words.get(open).is_none_or(|s| s != "<") {
                        continue;
                    }
                    let end = generics::after(words, open);
                    if end <= open + 1 {
                        continue;
                    }
                    let mut seen = false;
                    for (slot, arg) in signatures::parameters(words, open, end - 1)
                        .iter()
                        .enumerate()
                    {
                        if words[arg.start] != "const" {
                            continue;
                        }
                        let fail = |message: &str| (file, arg.start, message.to_owned());
                        if seen {
                            return Err(fail(
                                "only one const length parameter per declaration is supported",
                            ));
                        }
                        seen = true;
                        if arg.end != arg.start + 2 {
                            return Err(fail("expected const N for an array length parameter"));
                        }
                        let owner = &words[item.first + 1];
                        let name = &words[arg.start + 1];
                        match kind {
                            "struct" | "type" => {
                                index.types.insert(owner.clone(), slot);
                            }
                            "fn" | "impl" => (),
                            _ => return Err(fail(
                                "const lengths require a function, record, alias or implementation",
                            )),
                        }
                        let mut stop = item.end;
                        if words.get(stop).is_some_and(|s| s == "{") {
                            let mut depth = 1;
                            stop += 1;
                            while stop < words.len() {
                                match words[stop].as_str() {
                                    "{" => depth += 1,
                                    "}" => depth -= 1,
                                    _ => (),
                                }
                                if depth == 0 {
                                    break;
                                }
                                stop += 1;
                            }
                        }
                        scopes.push((end..stop, name.clone()));
                    }
                }
            }
            index.scopes.push(scopes);
        }
        Ok(index)
    }

    fn parameter(&self, file: usize, pos: usize, name: &str) -> bool {
        self.scopes[file]
            .iter()
            .any(|(span, n)| n == name && span.contains(&pos))
    }

    pub(super) fn resolve(
        &self,
        file: usize,
        start: usize,
        raw: &[String],
        values: &Values,
        user: bool,
    ) -> Result<String, Failure> {
        if raw.iter().any(|token| self.parameter(file, start, token)) {
            if raw.len() != 1 {
                return Err((
                    file,
                    start,
                    "use the const length on its own. Arithmetic on generic lengths is unsupported"
                        .into(),
                ));
            }
            return Ok(format!("@#{}", raw[0]));
        }
        let n = array_length(raw, values).map_err(|msg| (file, start, msg))?;
        Ok(if user {
            format!("@#{n}")
        } else {
            n.to_string()
        })
    }

    // Keep lexical names until binding. A leading @ on a token cannot be
    // supplied by RustV source and distinguishes a checked length from a
    // numeric literal in an ordinary type slot.
    pub(super) fn arguments(
        &self,
        file: usize,
        words: &[String],
        values: &Values,
        lengths: &mut BTreeMap<usize, (usize, String)>,
    ) -> Result<(), Failure> {
        if self.types.is_empty() {
            return Ok(());
        }
        for (open, token) in words.iter().enumerate().skip(1) {
            if token != "<" {
                continue;
            }
            if open >= 2 && matches!(words[open - 2].as_str(), "struct" | "type" | "fn") {
                continue;
            }
            let Some(&slot) = self.types.get(&words[open - 1]) else {
                continue;
            };
            let end = generics::after(words, open);
            if words[end - 1] != ">" {
                continue;
            }
            let args = signatures::parameters(words, open, end - 1);
            let Some(arg) = args.get(slot) else { continue };
            let start = arg.start;
            let raw = &words[start..arg.end];
            if raw == ["_"] {
                continue;
            }
            let result = self.resolve(file, start, raw, values, true)?;
            lengths.insert(start, (arg.end, result));
        }
        Ok(())
    }
}
