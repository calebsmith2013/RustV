// SPDX-License-Identifier: GPL-3.0-only
//! Read project symbols from the same scanner as the compiler. Index an
//! incomplete buffer as far as possible while the user is still typing.
use super::{
    protocol::{normalize, quote, Lines},
    sdk, tokens, workspace, Open,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Key {
    Module(String),
    Item(String, String),
    Binding(String, usize),
    Api(String),
}

pub(super) struct Definition {
    pub key: Key,
    pub name: String,
    pub index: usize,
    pub kind: u8,
    pub detail: String,
    pub docs: String,
    pub public: bool,
    pub limit: usize,
    pub params: Vec<String>,
}

pub(super) struct Document {
    pub uri: String,
    pub text: String,
    pub lines: Lines,
    pub names: Vec<String>,
    pub starts: Vec<usize>,
    pub namespace: String,
    pub imports: BTreeMap<String, (bool, String)>,
    pub definitions: Vec<Definition>,
    // Last token of a callback header -> opening pipe. Signature help
    // skips both the parameter commas and an optional result annotation.
    pub callback_headers: BTreeMap<usize, usize>,
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && s != "_"
}

impl Document {
    pub fn new(uri: String, text: String) -> Self {
        let lines = Lines::new(&text);
        let mut starts = vec![];
        let names = tokens(&text, &mut starts).unwrap_or_else(|_| {
            let stop = starts.last().copied().unwrap_or(0).min(text.len());
            starts.clear();
            let prefix = &text[..text.floor_char_boundary(stop)];
            super::super::lex(&super::super::interpolation::outer(prefix), &mut starts)
                .unwrap_or_default()
        });
        starts.truncate(names.len());
        let namespace = if names.first().is_some_and(|s| s == "module") {
            names.get(1).cloned().unwrap_or_default()
        } else {
            String::new()
        };
        let mut doc = Self {
            uri,
            text,
            lines,
            names,
            starts,
            namespace,
            imports: BTreeMap::new(),
            definitions: vec![],
            callback_headers: BTreeMap::new(),
        };
        doc.collect();
        doc
    }

    pub fn word(&self, i: usize) -> &str {
        self.names.get(i).map(String::as_str).unwrap_or("")
    }
    pub fn offset(&self, i: usize) -> usize {
        self.starts.get(i).copied().unwrap_or(self.text.len())
    }
    pub fn end(&self, i: usize) -> usize {
        self.offset(i) + self.word(i).len()
    }
    pub fn range(&self, i: usize) -> String {
        self.lines.range(&self.text, self.offset(i), self.end(i))
    }
    pub fn location(&self, i: usize) -> String {
        format!(
            "{{\"uri\":{},\"range\":{}}}",
            quote(&self.uri),
            self.range(i)
        )
    }
    pub fn token(&self, byte: usize) -> Option<usize> {
        let pos = self.starts.partition_point(|n| *n <= byte);
        for i in (pos.saturating_sub(2)..pos).rev() {
            if identifier(self.word(i)) && byte <= self.end(i) {
                return Some(i);
            }
        }
        None
    }
    fn text_span(&self, first: usize, last: usize) -> String {
        self.text
            .get(self.offset(first)..self.offset(last))
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn comment(&self, index: usize) -> String {
        let prefix = &self.text[..self.offset(index)];
        let mut lines = prefix.rsplit('\n');
        let _ = lines.next();
        let mut notes: Vec<_> = lines
            .map_while(|s| s.trim_start().strip_prefix("//"))
            .take(12)
            .map(|s| s.trim_start_matches('/').trim())
            .collect();
        notes.reverse();
        notes.join("\n")
    }
    fn import(&mut self, start: usize) {
        let kind = self.word(start + 1);
        let local = kind == "local";
        let i = start
            + if matches!(kind, "std" | "sdk" | "rust" | "local")
                || kind == "lantern" && self.word(start + 2) == "engine"
            {
                2
            } else {
                1
            };
        let name = self.word(i).to_owned();
        let alias = if self.word(i + 1) == "as" {
            self.word(i + 2).to_owned()
        } else {
            name.clone()
        };
        if !local {
            self.imports.insert(name.clone(), (false, name.clone()));
        }
        self.imports.insert(alias, (local, name));
    }
    fn binding(&mut self, i: usize, end: usize, detail: String) {
        let name = self.word(i).to_owned();
        if !identifier(&name) {
            return;
        }
        self.definitions.push(Definition {
            key: Key::Binding(self.uri.clone(), i),
            name,
            index: i,
            kind: 13,
            detail,
            docs: String::new(),
            public: false,
            limit: end,
            params: vec![],
        });
    }

    // A capture can be inside a field pattern. Skip record braces to find
    // either the surrounding let statement or the arm that owns the name.
    fn capture_end(&self, at: usize, closing: &[usize]) -> usize {
        let record = |i: usize| i >= 2 && self.word(i - 2) == ":" && self.word(i - 1) == ":";
        let block = |i: usize| self.word(i) == "{" && !record(i) && closing[i] > at;
        let context = (0..at)
            .rev()
            .find(|&i| block(i) || matches!(self.word(i), "let" | ";"));
        if context.is_some_and(|i| {
            self.word(i) == "let"
                && (i == 0 || !matches!(self.word(i - 1), "if" | "while" | "for" | "&&"))
        }) {
            return (0..at)
                .rev()
                .find(|&i| block(i))
                .map_or(closing.len(), |i| closing[i]);
        }
        (at + 1..closing.len())
            .find(|&i| block(i))
            .map_or(closing.len(), |i| closing[i])
    }

    // Index the names introduced by a destructuring pattern even when the
    // initializer or arm is still being edited. Skip paths, field labels,
    // constructors and constants. In a callback, index captures here too
    // so their scope ends at the next argument even for expression bodies.
    fn pattern_bindings(&mut self, open: usize, close: usize, end: usize) {
        if close >= self.names.len() { return; }
        for i in open + 1..close {
            let name = self.word(i);
            if !identifier(name)
                || matches!(name, "true" | "false" | "as")
                || self.word(i - 1) == "."
                || self.word(i - 1) == "as" && self.word(open) != "|"
                || i > 1 && self.word(i - 1) == ":" && self.word(i - 2) == ":"
                || matches!(self.word(i + 1), "(" | "." | ":")
                || self.definitions.iter().any(|item| item.kind == 14 && item.name == name)
            {
                continue;
            }
            self.binding(i, end, self.text_span(open, close + 1));
        }
    }

    fn callback(&mut self, open: usize, closing: &[usize]) -> Option<usize> {
        let count = closing.len();
        let close = if self.word(open) == "||" {
            open
        } else {
            let mut p = open + 1;
            while p < count && self.word(p) != "|" {
                match self.word(p) {
                    "(" | "{" | "[" => p = closing[p],
                    ")" | "}" | "]" | ";" => return None,
                    _ => (),
                }
                p += 1;
            }
            if p >= count { return None; }
            p
        };
        let mut body = close + 1;
        if self.word(body) == "-" && self.word(body + 1) == ">" {
            body = (body + 2..count).find(|&p| matches!(self.word(p), "{" | ";" | "}"))?;
            if self.word(body) != "{" { return None; }
        }
        self.callback_headers.insert(body - 1, open);
        let mut end = body;
        let mut types = 0usize;
        while end < count {
            match self.word(end) {
                "(" | "[" | "{" => end = closing[end],
                "<" if types > 0 || end > 0 && matches!(self.word(end - 1), ":" | "list" | "map" | "set") => types += 1,
                ">" => types = types.saturating_sub(1),
                "," if types == 0 => break,
                ")" | "]" | "}" | ";" => break,
                _ => (),
            }
            end += 1;
        }
        self.pattern_bindings(open, close, end);
        Some(body)
    }

    fn collect(&mut self) {
        let count = self.names.len();
        let mut closing = vec![count; count];
        let mut stack = vec![];
        for (i, name) in self.names.iter().enumerate() {
            match name.as_str() {
                "{" | "(" | "[" => stack.push(i),
                "}" | ")" | "]" => {
                    if let Some(open) = stack.pop() {
                        closing[open] = i;
                    }
                }
                _ => (),
            }
        }
        let mut blocks = vec![];
        let mut i = 0;
        while i < count {
            let kw = self.word(i);
            match kw {
                "{" => blocks.push(closing[i]),
                "}" => {
                    blocks.pop();
                }
                "use" if blocks.is_empty() => self.import(i),
                "|" | "||" if i > 0 && matches!(self.word(i - 1), "(" | "," | ":") => {
                    if let Some(body) = self.callback(i, &closing) {
                        i = body;
                        continue;
                    }
                }
                "as" if !blocks.is_empty() => {
                    self.binding(
                        i + 1,
                        self.capture_end(i, &closing),
                        self.text_span(i, i + 2),
                    );
                }
                "module" if i == 0 && !self.namespace.is_empty() => {
                    self.definitions.push(Definition {
                        key: Key::Module(self.namespace.clone()),
                        name: self.namespace.clone(),
                        index: i + 1,
                        kind: 2,
                        detail: format!("module {}", self.namespace),
                        docs: self.comment(i),
                        public: true,
                        limit: count,
                        params: vec![],
                    });
                }
                "fn" | "struct" | "enum" | "const" | "type"
                    if blocks.is_empty() && identifier(self.word(i + 1)) =>
                {
                    let kind = match kw {
                        "fn" => 12,
                        "struct" => 23,
                        "enum" => 10,
                        "type" => 26,
                        _ => 14,
                    };
                    let name = self.word(i + 1).to_owned();
                    let mut start = i;
                    while start > 0
                        && matches!(
                            self.word(start - 1),
                            "pub" | "copy" | "eq" | "json" | "sparse"
                        )
                    {
                        start -= 1;
                    }
                    let public = self.namespace.is_empty() || self.word(start) == "pub";
                    let end = (i + 2..count)
                        .find(|&j| matches!(self.word(j), "{" | ";"))
                        .unwrap_or(count);
                    let mut params = vec![];
                    if kind == 12 || kind == 23 {
                        if let Some(open) = (i + 2..end).find(|&j| self.word(j) == "(") {
                            let close = closing[open].min(end);
                            let mut first = open + 1;
                            let mut depth = 0usize;
                            for j in first..=close {
                                if j == close || depth == 0 && self.word(j) == "," {
                                    if j > first {
                                        let detail = self.text_span(first, j);
                                        if kind == 12 && j > first + 1 {
                                            let limit = closing.get(end).copied().unwrap_or(count);
                                            self.binding(j - 1, limit, detail.clone());
                                        }
                                        params.push(detail);
                                    }
                                    first = j + 1;
                                } else {
                                    match self.word(j) {
                                        "<" | "(" => depth += 1,
                                        ">" if self.word(j - 1) != "-" => {
                                            depth = depth.saturating_sub(1)
                                        }
                                        ")" => depth = depth.saturating_sub(1),
                                        _ => (),
                                    }
                                }
                            }
                        }
                    }
                    let key = Key::Item(self.namespace.clone(), name.clone());
                    self.definitions.push(Definition {
                        key,
                        name,
                        index: i + 1,
                        kind,
                        detail: self.text_span(start, end),
                        docs: self.comment(start),
                        public,
                        limit: count,
                        params,
                    });
                    i = end;
                    continue;
                }
                "let" if !blocks.is_empty() => {
                    let j = i + 1 + usize::from(self.word(i + 1) == "mut");
                    if matches!(self.word(j), "(" | "[") {
                        self.pattern_bindings(j, closing[j], self.capture_end(j, &closing));
                    } else if self.word(j + 1) == "(" {
                        self.pattern_bindings(j + 1, closing[j + 1], self.capture_end(j, &closing));
                    } else if self.word(j + 1) == "=" || self.word(j + 1) == ":" && self.word(j + 2) != ":" {
                        let last = (j + 1..count)
                            .find(|&p| matches!(self.word(p), "=" | ";"))
                            .unwrap_or(j + 1);
                        self.binding(j, *blocks.last().unwrap(), self.text_span(i, last));
                    }
                }
                "for" if !blocks.is_empty() => {
                    let end = (i + 1..count)
                        .find(|&j| self.word(j) == "{")
                        .map(|j| closing[j])
                        .unwrap_or(count);
                    if self.word(i + 1) != "let" {
                        let mut first = i + 1;
                        for _ in 0..2 {
                            let last = if matches!(self.word(first), "(" | "[") {
                                self.pattern_bindings(first, closing[first], end);
                                closing[first]
                            } else {
                                self.binding(first, end, self.text_span(i, first + 1));
                                first
                            };
                            if self.word(last + 1) != "," { break; }
                            first = last + 2;
                        }
                    }
                }
                "(" if i > 0 && matches!(self.word(i - 1), "{" | "}" | "|")
                    && matches!(self.word(closing[i] + 1), "{" | "if" | "as" | "|") =>
                {
                    self.pattern_bindings(i, closing[i], self.capture_end(i, &closing));
                }
                _ => (),
            }
            i += 1;
        }
    }

    pub fn binding_at(&self, name: &str, i: usize) -> Option<&Definition> {
        self.definitions
            .iter()
            .rev()
            .find(|d| d.kind == 13 && d.name == name && d.index <= i && i <= d.limit)
    }

    pub fn key(&self, i: usize) -> Option<Key> {
        let name = self.word(i);
        if !identifier(name) {
            return None;
        }
        if i >= 2 && self.word(i - 1) == "." {
            let (local, module) = self.imports.get(self.word(i - 2))?;
            return Some(if *local {
                Key::Item(module.clone(), name.to_owned())
            } else {
                Key::Api(format!("{module}.{name}"))
            });
        }
        if let Some(binding) = self.binding_at(name, i) {
            return Some(binding.key.clone());
        }
        if i > 0 && matches!(self.word(i - 1), "local" | "module") {
            return Some(Key::Module(name.to_owned()));
        }
        if let Some((true, module)) = self.imports.get(name) {
            return Some(Key::Module(module.clone()));
        }
        Some(Key::Item(self.namespace.clone(), name.to_owned()))
    }
}

pub(super) struct Index {
    pub files: BTreeMap<PathBuf, Document>,
    pub paths: Vec<PathBuf>,
}

impl Index {
    pub fn new(path: &Path, open: &BTreeMap<PathBuf, Open>) -> Self {
        let mut selected = BTreeSet::new();
        let mut paths = vec![];
        if let Some(folder) = path.parent().and_then(workspace::root) {
            if let Ok(project) = workspace::Project::load(folder) {
                let tests = project
                    .tests()
                    .unwrap_or_default()
                    .into_iter()
                    .map(normalize)
                    .collect::<Vec<_>>();
                selected.extend(project.files.into_iter().map(normalize));
                // Keep test references navigable without compiling test-only
                // declarations into an application unless a test is open.
                let testing = tests.iter().any(|p| open.contains_key(p) || p == path);
                paths.extend(selected.iter().cloned());
                if testing {
                    paths.extend(tests.iter().cloned());
                }
                selected.extend(tests);
                if selected.contains(path) {
                    paths.sort();
                    paths.dedup();
                } else {
                    paths.clear();
                    selected.clear();
                }
            }
        }
        if paths.is_empty() {
            paths.push(path.to_owned());
        }
        selected.insert(path.to_owned());
        let mut files = BTreeMap::new();
        for p in selected {
            if let Some(doc) = open.get(&p) {
                files.insert(p, Document::new(doc.uri.clone(), doc.text.clone()));
            } else if let (Ok(uri), Ok(src)) = (sdk::file_url(&p), std::fs::read_to_string(&p)) {
                files.insert(p, Document::new(uri, src));
            }
        }
        Self { files, paths }
    }
    pub fn find(&self, key: &Key) -> Option<(&Document, &Definition)> {
        self.files.values().find_map(|doc| {
            doc.definitions
                .iter()
                .find(|d| &d.key == key)
                .map(|d| (doc, d))
        })
    }
    pub fn resolve(&self, doc: &Document, i: usize) -> Option<Key> {
        let mut key = doc.key(i)?;
        if let Key::Item(ns, name) = &key {
            if !ns.is_empty() && doc.word(i.saturating_sub(1)) != "." && self.find(&key).is_none() {
                key = Key::Item(String::new(), name.clone());
            }
        }
        if let Key::Item(ns, name) = &key {
            if ns.is_empty() && self.find(&key).is_none() {
                return Some(Key::Api(name.to_owned()));
            }
        }
        Some(key)
    }
}
