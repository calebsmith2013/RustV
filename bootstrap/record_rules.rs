// SPDX-License-Identifier: GPL-3.0-only
//! Strip field modifiers once before signature discovery. Keep the same
//! record layout and token offsets for all existing parser passes.
use super::{constants::{Failure, Source}, modules};
#[cfg(not(rv_scanner))]
use super::{generics, signatures, symbols};
#[cfg(rv_scanner)]
use super::scanner;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
pub(super) struct Migration {
    // Strings are canonical escaped literal tokens, including quotes.
    pub aliases: Vec<String>,
    pub default: Option<Vec<String>>,
}

// Defaults are evaluated once with the same checked operations as constants.
// The parser removes modifiers before module binding, so resolve constant
// identifiers in the record's own module here.
pub(super) fn default_value(
    tokens: &[String],
    declarations: &super::declarations::Declarations,
) -> super::Result<super::constants::Value> {
    #[cfg(rv_scanner)]
    let local = scanner::rv_record_defaults(
        scanner::RvList::new(tokens.to_vec()), modules::symbol(&declarations.namespace, ""),
    ).into_vec();
    #[cfg(not(rv_scanner))]
    let local: Vec<_> = tokens
        .iter()
        .map(|token| {
            if token.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && !matches!(token.as_str(), "true" | "false")
            {
                modules::symbol(&declarations.namespace, token)
            } else {
                token.clone()
            }
        })
        .collect();
    super::constants::scalar(&local, &declarations.constants)
}

#[derive(Clone, Default)]
pub(super) struct Record {
    pub strict: bool,
    pub migrations: BTreeMap<String, Migration>,
    module: String,
    pub private: BTreeSet<String>,
}

#[derive(Default)]
pub(super) struct Records {
    pub namespace: String,
    declarations: BTreeMap<String, Record>,
}

impl Records {
    #[cfg(not(rv_scanner))]
    pub fn collect(
        &mut self,
        index: usize,
        module: &str,
        source: &mut Source,
    ) -> Result<(), Failure> {
        if !source
            .words
            .iter()
            .any(|s| matches!(s.as_str(), "private" | "alias" | "default" | "strict"))
        {
            return Ok(());
        }
        let skip = self.modifiers(index, module, source)?;
        if !skip.is_empty() {
            let Source { words, starts } = std::mem::take(source);
            for (i, (word, start)) in words.into_iter().zip(starts).enumerate() {
                if !skip.contains(&i) {
                    source.words.push(word);
                    source.starts.push(start);
                }
            }
        }
        Ok(())
    }

    #[cfg(rv_scanner)]
    pub fn collect(
        &mut self,
        index: usize,
        module: &str,
        source: &mut Source,
    ) -> Result<(), Failure> {
        let (records, parts) = scanner::with_words(&mut source.words, |words| {
            scanner::rv_modifier_layout(words, |name| format!("{name:?}"))
        }).map_err(|(pos, reason)| (index, pos as usize, reason))?;
        source.apply_layout(parts);
        for record in records.into_vec() {
            let mut rule = Record {
                module: module.into(),
                strict: record.p_strict.is_some(),
                ..Default::default()
            };
            for field in record.p_fields.into_vec() {
                if field.p_hidden {
                    rule.private.insert(field.p_name);
                } else {
                    let entry = rule.migrations.entry(field.p_name).or_default();
                    entry.aliases.extend(field.p_aliases.into_vec());
                    if let Some(tokens) = field.p_fallback {
                        entry.default = Some(tokens.into_vec());
                    }
                }
            }
            self.declarations.insert(modules::symbol(module, &record.p_name), rule);
        }
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn modifiers(
        &mut self,
        index: usize,
        module: &str,
        source: &mut Source,
    ) -> Result<BTreeSet<usize>, Failure> {
        let symbols = symbols::source_symbols(&mut source.words);
        let words = &source.words;
        let mut skip = BTreeSet::new();
        for item in symbols {
            let first = item.first;
            if words[first] != "struct" || item.end <= first + 3 || words[item.end - 1] != ")" {
                continue;
            }
            let open = generics::after(words, first + 2);
            if open >= item.end || words[open] != "(" {
                continue;
            }
            let label = &words[first + 1];
            let mut rule = Record {
                module: module.into(),
                ..Default::default()
            };
            let mut before = first;
            while before > 0 && matches!(words[before - 1].as_str(), "sparse" | "strict") {
                before -= 1;
                if words[before] == "strict" {
                    if rule.strict {
                        return Err((index, before, "duplicate strict modifier".into()));
                    }
                    rule.strict = true;
                    skip.insert(before);
                }
            }
            let typed = before > 0 && matches!(words[before - 1].as_str(), "json" | "csv");
            if rule.strict && !typed {
                return Err((index, before, "strict requires a json or csv record".into()));
            }
            let args = signatures::parameters(words, open, item.end - 1);
            // Include fields that follow an alias before accepting its spelling.
            let mut spellings: BTreeSet<_> = args
                .iter()
                .map(|arg| format!("{:?}", words[arg.name]))
                .collect();
            for arg in args {
                let mut pos = arg.start;
                let field = &words[arg.name];
                if words[pos] == "private"
                    && pos + 1 < arg.name
                    && !matches!(words[pos + 1].as_str(), "<" | "." | ":")
                {
                    if typed {
                        return Err((index, pos, format!("automatic decoding would bypass private fields of {label}. Decode a public record and validate it first")));
                    }
                    rule.private.insert(field.clone());
                    skip.insert(pos);
                    pos += 1;
                }
                while pos + 1 < arg.name
                    && matches!(words[pos].as_str(), "alias" | "default")
                    && words[pos + 1] == "("
                {
                    let fail = |msg: &str| (index, pos, format!("{label}.{field}: {msg}"));
                    if !typed {
                        return Err(fail("alias and default require a json or csv record"));
                    }
                    let mut level = 1;
                    let mut end = pos + 2;
                    while end < arg.name {
                        match words[end].as_str() {
                            "(" => level += 1,
                            ")" => level -= 1,
                            _ => (),
                        }
                        if level == 0 {
                            break;
                        }
                        end += 1;
                    }
                    if level != 0 || end + 1 >= arg.name {
                        return Err(fail("expected a field type after the modifier"));
                    }
                    let input = &words[pos + 2..end];
                    let entry = rule.migrations.entry(field.clone()).or_default();
                    if words[pos] == "alias" {
                        if input.len() != 1 || !input[0].starts_with('"') || input[0].len() <= 2 {
                            return Err(fail("alias needs a nonempty string literal"));
                        }
                        if !spellings.insert(input[0].clone()) {
                            return Err(fail(&format!("duplicate input name {}", input[0])));
                        }
                        entry.aliases.push(input[0].clone());
                    } else {
                        if input.is_empty() {
                            return Err(fail("default needs a constant value"));
                        }
                        if entry.default.replace(input.to_vec()).is_some() {
                            return Err(fail("duplicate default for field"));
                        }
                    }
                    skip.extend(pos..=end);
                    pos = end + 1;
                }
            }
            if !rule.private.is_empty() || rule.strict || !rule.migrations.is_empty() {
                self.declarations
                    .insert(modules::symbol(module, label), rule);
            }
        }
        Ok(skip)
    }

    pub fn schema(&self, name: &str) -> Record {
        self.declarations.get(name).cloned().unwrap_or_default()
    }

    fn external(&self, name: &str) -> Option<&Record> {
        self.declarations
            .get(name)
            .filter(|r| r.module != self.namespace)
    }

    pub fn hidden(&self, name: &str, field: &str) -> bool {
        self.external(name)
            .is_some_and(|r| r.private.contains(field))
    }

    pub fn restricted(&self, target: &str) -> bool {
        target
            .strip_prefix("rv_")
            .and_then(|name| self.external(name))
            .is_some_and(|r| !r.private.is_empty())
    }
}
