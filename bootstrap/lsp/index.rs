// SPDX-License-Identifier: GPL-3.0-only
//! Read project symbols from the same scanner as the compiler. Index an
//! incomplete buffer as far as possible while the user is still typing.
#[cfg(rv_scanner)]
use super::super::scanner;
use super::super::package_scope::Packages;
use super::{
    protocol::{normalize, quote, Lines},
    sdk, tokens, workspace, Open,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[cfg(rv_scanner)]
pub(super) use scanner::rv_EditorKey as Key;

// Match the spelling and ordering of the RustV variants in the seed.
#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Key {
    v_Module(String),
    v_Item(String, String),
    v_Method(String, String, String),
    v_Variant(String, String, String),
    v_Field(String, String, String),
    v_Binding(String, u64),
    v_Api(String),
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

#[cfg(rv_scanner)]
impl From<scanner::rv_EditorDefinition> for Definition {
    fn from(entry: scanner::rv_EditorDefinition) -> Self {
        Self {
            key: entry.p_key,
            name: entry.p_name,
            index: entry.p_index as usize,
            kind: entry.p_kind as u8,
            detail: entry.p_detail,
            docs: entry.p_docs,
            public: entry.p_exported,
            limit: entry.p_limit as usize,
            params: entry.p_params.into_vec(),
        }
    }
}

pub(super) struct Document {
    pub uri: String,
    pub text: String,
    pub lines: Lines,
    pub names: Vec<String>,
    pub starts: Vec<usize>,
    pub namespace: String,
    pub imports: BTreeMap<String, (bool, String)>,
    local_imports: BTreeMap<usize, String>,
    pub definitions: Vec<Definition>,
    // Always rebuild for new text, including a reused prefix. The table
    // holds only indices into the completed, qualified document.
    #[cfg(rv_scanner)]
    directory: std::cell::OnceCell<scanner::rv_EditorDirectory>,
    // First token of the method name -> trait name in impl Trait for Type.
    pub contracts: BTreeMap<usize, usize>,
    // Include empty implementations, which may inherit every method.
    pub(super) implementations: Vec<(String, usize)>,
    // Last token of a callback header -> opening pipe. Signature help
    // skips both the parameter commas and an optional result annotation.
    pub callback_headers: BTreeMap<usize, usize>,
    // A local only shadows an outer binding after its initializer.
    visible_from: BTreeMap<usize, usize>,
    // Token index and definition count immediately before a free function.
    #[cfg(rv_scanner)]
    restarts: Vec<(usize, usize)>,
}

#[cfg(rv_scanner)]
fn identifier(s: &str) -> bool {
    let byte = |i: usize| s.as_bytes().get(i).map_or(256, |b| *b as u64);
    scanner::rv_editor_identifier(byte(0), byte(1))
}

#[cfg(not(rv_scanner))]
fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && s != "_"
}

impl Document {
    pub fn read(path: &Path, open: &super::Buffers) -> Option<Self> {
        Self::refresh(path, open, None, Self::indexed)
    }

    fn refresh(
        path: &Path,
        open: &super::Buffers,
        old: Option<Self>,
        load: fn(String, String, Option<Self>) -> Self,
    ) -> Option<Self> {
        let (uri, text) = match open.get(path) {
            Some(doc) => (doc.uri.clone(), doc.text.clone()),
            None => (sdk::file_url(path).ok()?, std::fs::read_to_string(path).ok()?),
        };
        // Read the live text every time. File timestamps do not tell us
        // whether a close, save or filesystem edit changed the document.
        match old {
            Some(doc) if doc.uri == uri && doc.text == text => Some(doc),
            old => Some(load(uri, text, old)),
        }
    }

    fn source(uri: String, text: String) -> Self {
        Self {
            uri,
            lines: Lines::new(&text),
            text,
            names: vec![],
            starts: vec![],
            namespace: String::new(),
            imports: BTreeMap::new(),
            local_imports: BTreeMap::new(),
            definitions: vec![],
            #[cfg(rv_scanner)]
            directory: Default::default(),
            callback_headers: BTreeMap::new(),
            contracts: BTreeMap::new(),
            implementations: vec![],
            visible_from: BTreeMap::new(),
            #[cfg(rv_scanner)]
            restarts: vec![],
        }
    }

    // Standard diagnostics already have byte ranges. Scan only changed
    // sources which might require a separate package check.
    pub(super) fn check_imports(uri: String, text: String) -> Self {
        let mut doc = Self::source(uri, text);
        #[cfg(rv_scanner)]
        let candidate = scanner::rv_editor_package_candidate(doc.text.clone());
        #[cfg(not(rv_scanner))]
        let candidate = doc.text.contains("use") && (doc.text.contains("rust") || doc.text.contains("sdk"));
        if candidate { doc.scan(); }
        doc
    }

    pub fn new(uri: String, text: String) -> Self {
        Self::indexed(uri, text, None)
    }

    fn indexed(uri: String, text: String, previous: Option<Self>) -> Self {
        let mut doc = Self::source(uri, text);
        doc.scan();
        doc.namespace = doc.module_name().to_owned();
        // Always run the real lexer, including its unfinished-string
        // recovery. Reuse symbols only through a verified token boundary.
        #[cfg(rv_scanner)]
        let from = previous.and_then(|old| doc.reuse(old)).unwrap_or(0);
        #[cfg(not(rv_scanner))]
        let from = { let _ = previous; 0 };
        doc.collect(from);
        doc
    }

    #[cfg(rv_scanner)]
    fn reuse(&mut self, mut old: Self) -> Option<usize> {
        if old.uri != self.uri { return None; }
        let restart = scanner::rv_editor_restart(
            old.restarts.len() as u64,
            |i| old.offset(old.restarts[i as usize].0 + 1) as u64,
            |first, end| {
                let range = first as usize..end as usize;
                self.text.as_bytes().get(range.clone()) == Some(&old.text.as_bytes()[range])
            },
        )? as usize;
        let (at, count) = old.restarts[restart];
        let mut visible = old.visible_from.iter();
        if !scanner::rv_editor_reusable(
            at as u64, count as u64,
            self.starts.get(..=at) == old.starts.get(..=at)
                && self.names.get(..=at) == old.names.get(..=at),
            || old.names[at..].iter().any(|word| word == "use"),
            |i| {
                let d = &old.definitions[i as usize];
                (d.kind.into(), d.limit as u64)
            },
            || visible.next().map(|(&i, &end)| (i as u64, end as u64)),
        ) {
            return None;
        }
        old.definitions.truncate(count);
        if let Some(module) = old.definitions.first_mut().filter(|d| d.kind == 2) {
            module.limit = self.names.len();
        }
        old.restarts.truncate(restart + 1);
        old.visible_from.retain(|&i, _| i < at);
        old.callback_headers.retain(|&i, _| i < at);
        self.restarts = old.restarts;
        self.definitions = old.definitions;
        self.visible_from = old.visible_from;
        self.callback_headers = old.callback_headers;
        self.imports = old.imports;
        self.local_imports = old.local_imports;
        Some(at)
    }

    pub(super) fn scan(&mut self) {
        if !self.names.is_empty() { return; }
        let mut starts = vec![];
        let text = &self.text;
        let names = tokens(text, &mut starts).unwrap_or_else(|_| {
            let stop = starts.last().copied().unwrap_or(0).min(text.len());
            starts.clear();
            let prefix = &text[..text.floor_char_boundary(stop)];
            super::super::lex(&super::super::interpolation::outer(prefix), &mut starts)
                .unwrap_or_default()
        });
        starts.truncate(names.len());
        self.names = names;
        self.starts = starts;
    }

    pub fn word(&self, i: usize) -> &str {
        self.names.get(i).map(String::as_str).unwrap_or("")
    }
    pub fn offset(&self, i: usize) -> usize {
        self.starts.get(i).copied().unwrap_or(self.text.len())
    }
    pub fn end(&self, i: usize) -> usize {
        super::super::source_diagnostics::token_end(
            &self.text, self.offset(i), self.offset(i + 1), self.word(i),
        )
    }
    pub fn gap(&self, i: usize) -> Option<&str> {
        self.text.get(self.end(i)..self.offset(i + 1))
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
    #[cfg(rv_scanner)]
    pub fn token(&self, byte: usize) -> Option<usize> {
        scanner::rv_editor_token(
            self.starts.len() as u64, byte as u64, |i| self.starts[i as usize] as u64,
            |i| identifier(self.word(i as usize)), |i| self.end(i as usize) as u64,
        ).map(|i| i as usize)
    }

    #[cfg(not(rv_scanner))]
    pub fn token(&self, byte: usize) -> Option<usize> {
        let pos = self.starts.partition_point(|n| *n <= byte);
        for i in (pos.saturating_sub(2)..pos).rev() {
            if identifier(self.word(i)) && byte <= self.end(i) {
                return Some(i);
            }
        }
        None
    }
    #[cfg(rv_scanner)]
    fn text_span(&self, first: usize, last: usize) -> String {
        scanner::rv_editor_text_span(first as u64, last as u64, self.names.len() as u64, |i| {
            let i = i as usize;
            let raw = self.text.get(self.offset(i)..self.offset(i + 1))?;
            Some((self.word(i).to_owned(), raw.to_owned()))
        })
    }

    #[cfg(rv_scanner)]
    fn comment(&self, index: usize) -> String {
        let mut lines = self.text[..self.offset(index)].rsplit('\n').skip(1);
        scanner::rv_editor_notes(|| lines.next().map(str::to_owned))
    }

    #[cfg(not(rv_scanner))]
    fn text_span(&self, first: usize, last: usize) -> String {
        // Keep the source spelling inside strings (including default
        // arguments). Whitespace and comments between tokens are trivia.
        let mut result = String::new();
        for i in first..last.min(self.names.len()) {
            let start = self.offset(i);
            let end = self.offset(i + 1);
            let Some(raw) = self.text.get(start..end) else {
                continue;
            };
            if let Some(gap) = raw.strip_prefix(self.word(i)) {
                result.push_str(self.word(i));
                if !gap.is_empty() && i + 1 < last {
                    result.push(' ');
                }
            } else {
                result.push_str(raw.trim_end());
                if raw.ends_with(char::is_whitespace) && i + 1 < last {
                    result.push(' ');
                }
            }
        }
        result
    }
    #[cfg(not(rv_scanner))]
    fn comment(&self, index: usize) -> String {
        let prefix = &self.text[..self.offset(index)];
        let mut lines = prefix.rsplit('\n');
        let _ = lines.next();
        let mut notes: Vec<_> = lines
            .map_while(|s| s.trim_start().strip_prefix("//"))
            .map(|s| s.trim_start_matches('/').trim())
            .take_while(|s| !s.starts_with("SPDX-License-Identifier:"))
            .collect();
        notes.reverse();
        notes.join("\n")
    }
    #[cfg(rv_scanner)]
    fn import(&mut self, start: usize) {
        let entry = scanner::rv_editor_import(start as u64, |i| self.word(i as usize).to_owned());
        if entry.p_lantern {
            self.imports.insert("lantern".into(), (false, "lantern".into()));
        }
        if entry.p_local {
            self.local_imports.insert(entry.p_index as usize, entry.p_alias.clone());
        } else {
            self.imports.insert(entry.p_name.clone(), (false, entry.p_name.clone()));
        }
        self.imports.insert(entry.p_alias, (entry.p_local, entry.p_name));
    }

    #[cfg(not(rv_scanner))]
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
        let i = if local && self.word(i+1) == "." { i+2 } else { i };
        let name = self.word(i).to_owned();
        let alias = if self.word(i + 1) == "as" {
            self.word(i + 2).to_owned()
        } else {
            name.clone()
        };
        if kind == "lantern" && name == "engine" {
            self.imports.insert("lantern".into(), (false, "lantern".into()));
        }
        if !local {
            self.imports.insert(name.clone(), (false, name.clone()));
        }
        if local {
            self.local_imports.insert(i, alias.clone());
        }
        self.imports.insert(alias, (local, name));
    }
    #[cfg(rv_scanner)]
    fn binding(&mut self, i: usize, end: usize, detail: String) {
        if let Some(entry) = scanner::rv_editor_local_definition(
            self.uri.clone(), self.word(i).to_owned(), i as u64, end as u64, detail,
        ) {
            self.definitions.push(entry.into());
        }
    }

    #[cfg(not(rv_scanner))]
    fn binding(&mut self, i: usize, end: usize, detail: String) {
        let name = self.word(i).to_owned();
        if !identifier(&name) {
            return;
        }
        self.definitions.push(Definition {
            key: Key::v_Binding(self.uri.clone(), i as u64),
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
    #[cfg(not(rv_scanner))]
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
    #[cfg(rv_scanner)]
    fn pattern_bindings(&mut self, open: usize, close: usize, end: usize) {
        let indices = scanner::rv_editor_bindings(
            open as u64, close as u64, self.names.len() as u64, |i| self.word(i as usize).to_owned(),
            |name| self.definitions.iter().any(|item| item.kind == 14 && item.name == name),
        );
        for &i in indices.as_slice() {
            self.binding(i as usize, end, self.text_span(open, close + 1));
        }
    }

    #[cfg(not(rv_scanner))]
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

    #[cfg(not(rv_scanner))]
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
                "<" if types > 0 || end > 0 && matches!(self.word(end - 1), ":" | "array" | "list" | "map" | "set") => types += 1,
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

    #[cfg(not(rv_scanner))]
    fn initializer_end(&self, start: usize, closing: &[usize], conditional: bool) -> usize {
        let mut i = start;
        while i < closing.len() {
            match self.word(i) {
                ";" => return i + 1,
                "&&" if conditional => return i + 1,
                "{" if conditional
                    && (i < 2 || self.word(i - 1) != ":" || self.word(i - 2) != ":") =>
                {
                    return i + 1
                }
                "{" | "[" | "(" => i = closing[i],
                "}" | "]" | ")" => break,
                _ => (),
            }
            i += 1;
        }
        closing.len()
    }

    #[cfg(rv_scanner)]
    pub fn initializer_last(&self, i: usize) -> Option<usize> {
        scanner::rv_editor_last(
            self.visible_from.get(&i).map(|n| *n as u64), |j| self.word(j as usize).to_owned(),
        ).map(|n| n as usize)
    }

    #[cfg(not(rv_scanner))]
    pub fn initializer_last(&self, i: usize) -> Option<usize> {
        let end = self.visible_from.get(&i)?.checked_sub(1)?;
        if self.word(end) == ";" { end.checked_sub(1) } else { None }
    }

    #[cfg(rv_scanner)]
    pub fn visible(&self, def: &Definition, at: usize) -> bool {
        scanner::rv_editor_visible(
            def.index as u64, def.limit as u64,
            self.visible_from.get(&def.index).map(|n| *n as u64), at as u64,
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn visible(&self, def: &Definition, at: usize) -> bool {
        def.index == at
            || (self
                .visible_from
                .get(&def.index)
                .copied()
                .unwrap_or(def.index)
                <= at
                && at <= def.limit)
    }

    #[cfg(not(rv_scanner))]
    fn field(
        &mut self,
        owner: &str,
        first: usize,
        index: usize,
        end: usize,
        public: bool,
        detail: String,
    ) {
        let name = self.word(index).to_owned();
        self.definitions.push(Definition {
            key: Key::v_Field(self.namespace.clone(), owner.to_owned(), name.clone()),
            name,
            index,
            kind: 8,
            detail,
            docs: self.comment(first),
            public,
            limit: end,
            params: vec![],
        });
    }

    #[cfg(not(rv_scanner))]
    fn variants(
        &mut self,
        owner: &str,
        variants: &[super::super::symbols::Variant],
        last: usize,
        public: bool,
    ) {
        for variant in variants {
            let i = variant.name;
            if i >= last || !identifier(self.word(i)) {
                break;
            }
            let name = self.word(i).to_owned();
            let mut end = i + 1;
            let mut params = Vec::new();
            if variant.close > i && end < last {
                let close = variant.close.min(last);
                for param in super::super::signatures::parameters(&self.names, end, close) {
                    let detail = self.text_span(param.start, param.end);
                    if self.word(end) == "{" && param.name > param.start {
                        self.field(&format!("{owner}::{name}"), param.start, param.name, close, public, detail.clone());
                    }
                    params.push(detail);
                }
                end = (close + 1).min(last);
            }
            self.definitions.push(Definition {
                key: Key::v_Variant(self.namespace.clone(), owner.to_owned(), name.clone()),
                name,
                index: i,
                kind: 22,
                detail: self.text_span(i, end),
                docs: self.comment(i),
                public,
                limit: end,
                params,
            });
        }
    }

    #[cfg(rv_scanner)]
    fn declaration(
        &mut self,
        i: usize,
        header: scanner::rv_EditorDeclaration,
        owner: Option<String>,
        variants: Option<&[super::super::symbols::Variant]>,
    ) {
        let spans = variants.unwrap_or_default().iter().map(|span| scanner::rv_VariantSpan {
            p_name: span.name as u64,
            p_close: span.close as u64,
        });
        let entries = scanner::rv_editor_definitions(
            self.uri.clone(), self.namespace.clone(), i as u64, header, owner,
            scanner::RvList::new(spans.collect()),
            |i| self.word(i as usize).to_owned(),
            |a,b| self.text_span(a as usize, b as usize),
            |i| self.comment(i as usize),
        );
        self.definitions.extend(entries.into_vec().into_iter().map(Definition::from));
    }

    fn collect(&mut self, from: usize) {
        let mut methods = BTreeMap::new();
        let mut variants = BTreeMap::new();
        if self
            .names
            .iter()
            .any(|n| matches!(n.as_str(), "impl" | "trait" | "enum"))
        {
            for symbol in super::super::symbols::source_symbols(&mut self.names) {
                if !symbol.variants.is_empty() {
                    variants.insert(symbol.first, symbol.variants);
                }
                if symbol.owner >= 2 && self.word(symbol.first) == "impl" && self.word(symbol.owner - 1) == "for" {
                    self.implementations.push((self.word(symbol.owner).into(), symbol.owner - 2));
                }
                if symbol.owner > 0 && self.word(symbol.first) == "fn" {
                    methods.insert(symbol.first, self.word(symbol.owner).to_owned());
                    if symbol.owner > 1 && self.word(symbol.owner - 1) == "for" {
                        self.contracts.insert(symbol.first + 1, symbol.owner - 2);
                    }
                }
            }
        }
        #[cfg(rv_scanner)]
        {
            use scanner::{rv_EditorLocal as Local, rv_EditorStep as Step};
            let global = self.namespace.is_empty();
            let positions = scanner::RvList::new(methods.keys().map(|&i| i as u64).collect());
            let steps = scanner::with_words(&mut self.names, |words| {
                scanner::rv_editor_index(words, global, positions, from as u64)
            });
            for step in steps.into_vec() {
                match step {
                    Step::v_Restart(at) => self.restarts.push((at as usize, self.definitions.len())),
                    Step::v_Module => self.definitions.push(scanner::rv_editor_module_definition(
                        self.namespace.clone(), self.names.len() as u64, self.comment(0),
                    ).into()),
                    Step::v_Import(i) => self.import(i as usize),
                    Step::v_Callback(open, last) => {
                        self.callback_headers.insert(last as usize, open as usize);
                    }
                    Step::v_Local(local, visible) => {
                        let before = self.definitions.len();
                        match local {
                            Local::v_Name(i, end, first, last) => {
                                let detail = self.text_span(first as usize, last as usize);
                                self.binding(i as usize, end as usize, detail);
                            }
                            Local::v_Pattern(open, close, end) => {
                                self.pattern_bindings(open as usize, close as usize, end as usize);
                            }
                        }
                        if let Some(at) = visible {
                            for binding in &self.definitions[before..] {
                                self.visible_from.insert(binding.index, at as usize);
                            }
                        }
                    }
                    Step::v_Declaration(i, header) => {
                        let i = i as usize;
                        self.declaration(i, header, methods.remove(&i), variants.get(&i).map(Vec::as_slice));
                    }
                }
            }
        }
        #[cfg(not(rv_scanner))]
        { let _ = from; self.collect_seed(methods, variants); }
    }

    #[cfg(not(rv_scanner))]
    fn collect_seed(
        &mut self,
        mut methods: BTreeMap<usize, String>,
        variants: BTreeMap<usize, Vec<super::super::symbols::Variant>>,
    ) {
        let count = self.names.len();
        let closing = {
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
            closing
        };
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
                "|" | "||" if i > 0 && matches!(self.word(i - 1), "(" | "," | ":" | "=" | "return" | "{" | "[") => {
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
                        key: Key::v_Module(self.namespace.clone()),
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
                "fn" | "struct" | "enum" | "const" | "type" | "trait"
                    if (blocks.is_empty() || methods.contains_key(&i)) && identifier(self.word(i + 1)) =>
                {
                    let kind = match kw {
                        "fn" if methods.contains_key(&i) => 6,
                        "fn" => 12,
                        "struct" => 23,
                        "enum" => 10,
                        "trait" => 11,
                        "type" => 26,
                        _ => 14,
                    };
                    let name = self.word(i + 1).to_owned();
                    let mut start = i;
                    while start > 0
                        && matches!(
                            self.word(start - 1),
                            "pub" | "copy" | "eq" | "ord" | "hash" | "json" | "csv" | "sparse" | "strict" | "host"
                        )
                    {
                        start -= 1;
                    }
                    let public = self.namespace.is_empty() || self.word(start) == "pub";
                    let mut end = (i + 2..count)
                        .find(|&j| matches!(self.word(j), "{" | ";"))
                        .unwrap_or(count);
                    let mut params = vec![];
                    let mut restricted = None;
                    if matches!(kind, 6 | 12 | 23) {
                        let after = super::super::generics::after(&self.names[..end], i + 2);
                        if let Some(open) = (after..end).find(|&j| self.word(j) == "(") {
                            if closing[open] < count && closing[open] > end {
                                end = (closing[open] + 1..count)
                                    .find(|&j| matches!(self.word(j), "{" | ";"))
                                    .unwrap_or(count);
                            }
                            let close = closing[open].min(end);
                            for param in super::super::signatures::parameters(&self.names, open, close) {
                                let detail = self.text_span(param.start, param.end);
                                let limit = if self.word(end) == ";" {
                                    end
                                } else {
                                    closing.get(end).copied().unwrap_or(count)
                                };
                                if kind == 6 && self.word(param.name) == "self" && params.is_empty() {
                                    self.binding(param.name, limit, format!("{} self", methods[&i]));
                                    continue;
                                }
                                if matches!(kind, 6 | 12) && param.name > param.start {
                                    self.binding(param.name, limit, detail.clone());
                                } else if kind == 23 && param.name > param.start {
                                    let private = self.word(param.start) == "private" && param.start + 1 < param.name
                                        && !matches!(self.word(param.start + 1), "<" | "." | ":");
                                    self.field(&name, param.start, param.name, end, public && !private, detail.clone());
                                    if private { restricted = Some(open); }
                                }
                                params.push(detail);
                            }
                        }
                    }
                    let mut next = end;
                    if kind == 10 && self.word(end) == "{" {
                        if let Some(spans) = variants.get(&i) {
                            self.variants(&name, spans, closing[end], public);
                        }
                        next = closing[end] + 1;
                    }
                    let key = if let Some(owner) = methods.remove(&i) {
                        Key::v_Method(self.namespace.clone(), owner, name.clone())
                    } else {
                        Key::v_Item(self.namespace.clone(), name.clone())
                    };
                    let detail = if let Some(open) = restricted {
                        params.clear();
                        format!("{} (private constructor)", self.text_span(start, open))
                    } else { self.text_span(start, end) };
                    self.definitions.push(Definition {
                        key,
                        name,
                        index: i + 1,
                        kind,
                        detail,
                        docs: self.comment(start),
                        public,
                        limit: end,
                        params,
                    });
                    i = next;
                    continue;
                }
                "let" if !blocks.is_empty() => {
                    let conditional =
                        i > 0 && matches!(self.word(i - 1), "if" | "while" | "for" | "&&");
                    let before = self.definitions.len();
                    let j = i + 1 + usize::from(self.word(i + 1) == "mut");
                    if matches!(self.word(j), "(" | "[") {
                        self.pattern_bindings(j, closing[j], self.capture_end(j, &closing));
                    } else if self.word(j + 1) == "(" {
                        self.pattern_bindings(j + 1, closing[j + 1], self.capture_end(j, &closing));
                    } else if self.word(j + 1) == "=" || self.word(j + 1) == ":" && self.word(j + 2) != ":" {
                        let last = (j + 1..count)
                            .find(|&p| matches!(self.word(p), "=" | ";"))
                            .unwrap_or(j + 1);
                        let limit = if conditional {
                            self.capture_end(j, &closing)
                        } else {
                            *blocks.last().unwrap()
                        };
                        self.binding(j, limit, self.text_span(i, last));
                    }
                    let at = self.initializer_end(j, &closing, conditional);
                    for binding in &self.definitions[before..] {
                        self.visible_from.insert(binding.index, at);
                    }
                }
                "for" if !blocks.is_empty() => {
                    let before = self.definitions.len();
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
                    let mut at = self.initializer_end(i + 1, &closing, true);
                    let mut pos = i + 1;
                    while pos < at {
                        let token = self.word(pos);
                        if token == "if" && self.word(pos - 1) != "in" { at = pos + 1; break; }
                        if matches!(token, "(" | "[") { pos = closing[pos]; }
                        pos += 1;
                    }
                    for binding in &self.definitions[before..] {
                        self.visible_from.insert(binding.index, at);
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

    #[cfg(rv_scanner)]
    fn directory(&self) -> scanner::rv_EditorDirectory {
        self.directory.get_or_init(|| scanner::rv_editor_directory(
            self.definitions.len() as u64, |i| {
                let def = &self.definitions[i as usize];
                (def.key.clone(), def.index as u64, def.kind as u64, def.name.clone())
            }, |i| self.word(self.definitions[i as usize].limit) == "{",
        )).clone()
    }

    #[cfg(rv_scanner)]
    pub fn binding_at(&self, name: &str, at: usize) -> Option<&Definition> {
        let index = scanner::rv_editor_binding_at(self.directory(), name.to_owned(),
            |i| self.visible(&self.definitions[i as usize], at),
        )?;
        self.definitions.get(index as usize)
    }

    #[cfg(not(rv_scanner))]
    pub fn binding_at(&self, name: &str, i: usize) -> Option<&Definition> {
        self.definitions
            .iter()
            .rev()
            .find(|d| d.kind == 13 && d.name == name && self.visible(d, i))
    }

    #[cfg(rv_scanner)]
    pub fn associated(&self, def: &Definition) -> bool {
        scanner::rv_editor_associated(
            def.kind as u64, def.index as u64, def.limit as u64, |i| self.word(i as usize).to_owned(),
            |start| super::super::signatures::receiver_width(&self.names[start as usize..]) as u64,
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn associated(&self, def: &Definition) -> bool {
        if def.kind != 6 { return false; }
        let Some(open) = (def.index + 1..def.limit).find(|&i| self.word(i) == "(") else {
            return false;
        };
        super::super::signatures::receiver_width(&self.names[open + 1..]) == 0
    }

    fn module_name(&self) -> &str {
        if self.word(0) == "module" { self.word(1) } else { "" }
    }

    // A package key and its local alias may have the same spelling.
    // Only the name after 'as' and uses of it belong to an alias rename.
    #[cfg(rv_scanner)]
    pub fn explicit_alias(&self, i: usize) -> bool {
        let name = self.word(i);
        self.local_imports.iter().any(|(&pos, alias)| {
            name == alias && scanner::rv_editor_explicit_alias(
                i as u64, pos as u64, |at| self.word(at as usize).to_owned(),
            )
        })
    }

    #[cfg(not(rv_scanner))]
    pub fn explicit_alias(&self, i: usize) -> bool {
        let name = self.word(i);
        self.local_imports.iter().any(|(&pos, alias)| {
            name == alias && self.word(pos+1) == "as" &&
                (i == pos+2 || self.word(i+1) == "." && self.word(i.saturating_sub(1)) != "local")
        })
    }

    #[cfg(rv_scanner)]
    pub fn key(&self, i: usize) -> Option<Key> {
        if !identifier(self.word(i)) { return None; }
        scanner::rv_editor_document_key(
            i as u64, self.namespace.clone(), |i| self.word(i as usize).to_owned(),
            |i| self.local_imports.get(&(i as usize)).cloned(),
            |name| self.imports.get(&name).cloned(),
            |i| scanner::rv_editor_token_slot(self.directory(), i)
                .map(|row| self.definitions[row as usize].key.clone()),
            |name, i| self.binding_at(&name, i as usize).map(|d| d.key.clone()),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn key(&self, i: usize) -> Option<Key> {
        let name = self.word(i);
        if !identifier(name) {
            return None;
        }
        if let Some(alias) = self.local_imports.get(&i) {
            return self.imports.get(alias).map(|(_, ns)| Key::v_Module(ns.clone()));
        }
        if let Some(def) = self.definitions.iter().find(|d| d.index == i) {
            return Some(def.key.clone());
        }
        if i >= 2 && self.word(i - 1) == "." {
            let (local, module) = self.imports.get(self.word(i - 2))?;
            return Some(if *local {
                Key::v_Item(module.clone(), name.to_owned())
            } else {
                Key::v_Api(format!("{module}.{name}"))
            });
        }
        if let Some(binding) = self.binding_at(name, i) {
            return Some(binding.key.clone());
        }
        if i > 0 && matches!(self.word(i - 1), "local" | "module") {
            return Some(Key::v_Module(name.to_owned()));
        }
        if let Some((true, module)) = self.imports.get(name) {
            return Some(Key::v_Module(module.clone()));
        }
        Some(Key::v_Item(self.namespace.clone(), name.to_owned()))
    }
}

type TraitName = (String, String);

impl Document {
    // Resolve aliases in the declaring file. Keep built-ins separate
    // from user traits, even when the parent is in the root module.
    #[cfg(rv_scanner)]
    pub(super) fn parents(&self, d: &Definition) -> (Vec<TraitName>, Vec<&str>) {
        let (names, bounds) = scanner::rv_editor_trait_parents(
            d.index as u64, self.namespace.clone(),
            |i| self.word(i as usize).to_owned(),
            |name| match self.imports.get(&name) {
                Some((true, module)) => Some(module.clone()),
                _ => None,
            },
            |name| super::super::constraints::BOUNDS.iter().any(|&(b, _)| b == name),
        );
        (names.into_vec(), bounds.as_slice().iter().map(|&i| self.word(i as usize)).collect())
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn parents(&self, d: &Definition) -> (Vec<TraitName>, Vec<&str>) {
        let mut names = Vec::new();
        let mut builtins = Vec::new();
        let mut i = d.index + 1;
        if self.word(i) == ":" {
            loop {
                i += 1;
                let name = self.word(i);
                if self.word(i + 1) == "." {
                    let Some((true, module)) = self.imports.get(name) else { break };
                    i += 2;
                    names.push((module.clone(), self.word(i).to_owned()));
                } else if super::super::constraints::BOUNDS.iter().any(|&(b, _)| b == name) {
                    builtins.push(name);
                } else if identifier(name) {
                    names.push((self.namespace.clone(), name.to_owned()));
                } else {
                    break;
                }
                if self.word(i + 1) != "+" { break; }
                i += 1;
            }
        }
        (names, builtins)
    }
}

pub(super) struct Index {
    pub ownership: Packages,
    pub files: BTreeMap<PathBuf, Document>,
    pub paths: Vec<PathBuf>,
    // Only complete, project-owned snapshots can be rewritten.
    pub owned: BTreeSet<PathBuf>,
}

impl Index {
    pub fn refresh(
        path: &Path,
        open: &BTreeMap<PathBuf, Open>,
        previous: &mut BTreeMap<PathBuf, Document>,
    ) -> Self {
        let mut index = Self::load(path, open, previous, Document::indexed);
        index.qualify();
        index
    }

    // The diagnostic worker owns its own cache. It needs project
    // membership, source and coordinates but no symbol or method tables.
    pub fn for_check(
        path: &Path,
        open: &super::Buffers,
        previous: &mut BTreeMap<PathBuf, Document>,
        targeted: bool,
    ) -> Self {
        if targeted {
            Self::load(path, open, previous, |uri, text, _| Document::source(uri, text))
        } else {
            Self::load(path, open, previous, |uri, text, _| Document::check_imports(uri, text))
        }
    }

    #[cfg(rv_scanner)]
    fn load(
        path: &Path,
        open: &super::Buffers,
        previous: &mut BTreeMap<PathBuf, Document>,
        load: fn(String, String, Option<Document>) -> Document,
    ) -> Self {
        use scanner::{rv_EditorProject as Input, RvList};
        let mut ownership = Packages::default();
        let input = match path.parent().and_then(workspace::root).map(workspace::Project::load) {
            None => Input::v_Single,
            Some(Err(_)) => Input::v_Broken,
            Some(Ok(project)) => {
                let members = |files: Vec<PathBuf>| RvList::new(files.into_iter().map(normalize).collect());
                let tests = project.tests().ok().map(members);
                ownership = project.packages;
                Input::v_Members(members(project.files), project.owned as u64, tests)
            }
        };
        let mut files = BTreeMap::new();
        let (project, paths, owned) = scanner::rv_editor_sources(
            path.to_owned(), input, |p| p == path, |p| open.contains_key(&p),
            |items| {
                let unique = items.into_vec().into_iter().collect::<BTreeSet<_>>();
                RvList::new(unique.into_iter().collect())
            },
            |p| {
                let Some(doc) = Document::refresh(&p, open, previous.remove(&p), load) else {
                    return false;
                };
                files.insert(p, doc);
                true
            },
        );
        Self {
            files, paths: paths.into_vec(), owned: owned.into_vec().into_iter().collect(),
            ownership: if project { ownership } else { Packages::default() },
        }
    }

    #[cfg(not(rv_scanner))]
    fn load(
        path: &Path,
        open: &super::Buffers,
        previous: &mut BTreeMap<PathBuf, Document>,
        load: fn(String, String, Option<Document>) -> Document,
    ) -> Self {
        let mut ownership = Packages::default();
        let mut selected = BTreeSet::new();
        let mut paths = vec![];
        let mut owned = BTreeSet::new();
        let mut complete = true;
        if let Some(folder) = path.parent().and_then(workspace::root) {
            if let Ok(project) = workspace::Project::load(folder) {
                let tests = project
                    .tests()
                    .unwrap_or_else(|_| {
                        complete = false;
                        vec![]
                    })
                    .into_iter()
                    .map(normalize)
                    .collect::<Vec<_>>();
                owned.extend(
                    project.files[..project.owned]
                        .iter()
                        .cloned()
                        .map(normalize),
                );
                owned.extend(tests.iter().cloned());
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
                    ownership = project.packages;
                    paths.sort();
                    paths.dedup();
                } else {
                    paths.clear();
                    selected.clear();
                    owned.clear();
                    complete = false;
                }
            } else {
                complete = false;
            }
        }
        if paths.is_empty() {
            paths.push(path.to_owned());
            owned.insert(path.to_owned());
        }
        selected.insert(path.to_owned());
        let mut files = BTreeMap::new();
        for p in selected {
            if let Some(doc) = Document::refresh(&p, open, previous.remove(&p), load) {
                files.insert(p, doc);
            } else {
                complete = false;
            }
        }
        if !complete {
            owned.clear();
        }
        Self { files, paths, owned, ownership }
    }
    // Use the original tokens on each refresh. A cached document can
    // acquire or lose a namesake when a manifest or another file changes.
    pub fn qualify(&mut self) {
        let scope = self.ownership.modules(self.files.iter().map(|(path, doc)| {
            (path.as_path(), doc.module_name())
        }));
        for (path, doc) in &mut self.files {
            let owner = self.ownership.owner(path);
            let namespace = scope.namespace(owner, doc.module_name());
            #[cfg(rv_scanner)]
            if namespace != doc.namespace { doc.directory.take(); }
            doc.namespace = namespace;
            for d in &mut doc.definitions {
                match &mut d.key {
                    Key::v_Module(ns) | Key::v_Item(ns, _) | Key::v_Method(ns, _, _)
                    | Key::v_Variant(ns, _, _) | Key::v_Field(ns, _, _) => ns.clone_from(&doc.namespace),
                    Key::v_Binding(..) | Key::v_Api(_) => (),
                }
            }
            for (&i, alias) in &doc.local_imports {
                let key = (doc.word(i-1) == ".").then(|| doc.word(i-2));
                let resolved = scope.resolve(&self.ownership, owner, key, doc.word(i));
                if let Ok(name) = resolved {
                    doc.imports.insert(alias.clone(), (true, name));
                } else {
                    doc.imports.remove(alias);
                }
            }
        }
    }
    #[cfg(rv_scanner)]
    pub fn find(&self, key: &Key) -> Option<(&Document, &Definition)> {
        self.files.values().find_map(|doc| {
            let row = scanner::rv_editor_declaration_slot(doc.directory(), key.clone())?;
            Some((doc, &doc.definitions[row as usize]))
        })
    }
    #[cfg(not(rv_scanner))]
    pub fn find(&self, key: &Key) -> Option<(&Document, &Definition)> {
        self.files.values().find_map(|doc| {
            doc.definitions
                .iter()
                .find(|d| &d.key == key)
                .map(|d| (doc, d))
        })
    }
    // Implementations of exported traits are public without a second pub.
    #[cfg(rv_scanner)]
    pub fn public(&self, doc: &Document, def: &Definition) -> bool {
        scanner::rv_editor_exported(def.public, || {
            let Key::v_Method(ns, owner, _) = &def.key else { return None; };
            let key = match doc.contracts.get(&def.index) {
                Some(pos) => doc.key(*pos)?,
                None => Key::v_Item(ns.clone(), owner.clone()),
            };
            let (_, item) = self.find(&key)?;
            Some((item.kind as u64, item.public))
        })
    }

    #[cfg(not(rv_scanner))]
    pub fn public(&self, doc: &Document, def: &Definition) -> bool {
        if def.public {
            return true;
        }
        let Key::v_Method(ns, owner, _) = &def.key else {
            return false;
        };
        let key = match doc.contracts.get(&def.index) {
            Some(pos) => doc.key(*pos),
            None => Some(Key::v_Item(ns.clone(), owner.clone())),
        };
        key.and_then(|key| self.find(&key))
            .is_some_and(|(_, item)| item.public && item.kind == 11)
    }

    #[cfg(rv_scanner)]
    pub fn variant_subject(&self, doc: &Document, i: usize, dotted: bool) -> Option<Key> {
        let pos = scanner::rv_editor_variant_start(
            i as u64, |i| doc.word(i as usize).to_owned(),
            |i| super::features::type_arguments_start(doc, i as usize).map(|n| n as u64),
            |name| doc.imports.contains_key(&name), dotted,
        )?;
        let pos = pos as usize;
        if pos > 0 && doc.word(pos - 1) == "." || doc.binding_at(doc.word(pos), pos).is_some() {
            return None;
        }
        let name = scanner::rv_editor_declared_name(0, doc.namespace.clone(), pos as u64,
            |i| doc.word(i as usize).to_owned(), |alias| doc.imports.get(&alias).cloned())?;
        scanner::rv_editor_variant_subject(doc.namespace.clone(), name, |ns, ty| {
            let (_, owner) = self.find(&Key::v_Item(ns, ty))?;
            Some((owner.kind as u64, owner.public))
        }, || self.declared_type(doc, pos, 0, String::new()))
    }

    #[cfg(rv_scanner)]
    pub fn variant_owner(&self, doc: &Document, i: usize) -> Option<TraitName> {
        let Key::v_Item(ns, name) = self.variant_subject(doc, i, false)? else { return None };
        Some((ns, name))
    }

    #[cfg(not(rv_scanner))]
    pub fn variant_owner(&self, doc: &Document, i: usize) -> Option<(String, String)> {
        if i < 3 || doc.word(i - 2) != ":" || doc.word(i - 1) != ":" {
            return None;
        }
        let mut pos = i - 3;
        if doc.word(pos) == ">" {
            pos = super::features::type_arguments_start(doc, pos)?.checked_sub(1)?;
        }
        if pos >= 2 && doc.word(pos - 1) == "." {
            pos -= 2;
        }
        let (ns, ty) = self.declared_type(doc, pos, 0)?;
        let (_, owner) = self.find(&Key::v_Item(ns.clone(), ty.clone()))?;
        (owner.kind == 10 && (ns == doc.namespace || owner.public)).then_some((ns, ty))
    }

    // Return declarations from trait bodies that are actually inherited.
    // Explicit overrides win. Leave ambiguous names without a definition.
    #[cfg(rv_scanner)]
    pub fn inherited(&self, ns: &str, owner: &str) -> Vec<(&Document, &Definition)> {
        let files: Vec<_> = self.files.values().collect();
        scanner::rv_editor_inherited(
            ns.to_owned(), owner.to_owned(), files.len() as u64,
            |i| {
                let file = files[i as usize];
                (file.namespace.clone(), file.implementations.len() as u64)
            }, |i, j| {
                let (name, token) = &files[i as usize].implementations[j as usize];
                (name.clone(), *token as u64)
            }, |i, token| files[i as usize].key(token as usize),
            |i| files[i as usize].directory(),
            |name| self.find(&Key::v_Method(ns.into(), owner.into(), name)).is_some(),
        ).as_slice().iter().map(|&(i, row)| {
            let file = files[i as usize];
            (file, &file.definitions[row as usize])
        }).collect()
    }

    #[cfg(not(rv_scanner))]
    pub fn inherited(&self, ns: &str, owner: &str) -> Vec<(&Document, &Definition)> {
        let mut defaults = BTreeMap::new();
        for file in self.files.values().filter(|f| f.namespace == ns) {
            for (name, index) in &file.implementations {
                if name != owner { continue; }
                let Some(Key::v_Item(module, contract)) = file.key(*index) else { continue };
                for source in self.files.values().filter(|f| f.namespace == module) {
                    for def in &source.definitions {
                        if !matches!(&def.key, Key::v_Method(_, ty, _) if ty == &contract)
                            || source.word(def.limit) != "{"
                            || self.find(&Key::v_Method(ns.into(), owner.into(), def.name.clone())).is_some()
                        {
                            continue;
                        }
                        defaults.entry(&def.name).and_modify(|old| *old = None).or_insert(Some((source, def)));
                    }
                }
            }
        }
        defaults.into_values().flatten().collect()
    }

    #[cfg(rv_scanner)]
    fn method(&self, module: String, owner: String, name: &str) -> Key {
        scanner::rv_editor_default_method(module, owner, name.to_owned(),
            |key| self.find(&key).is_some(),
            |ns, ty, name| self.inherited(&ns, &ty).into_iter().find(|(_, d)| d.name == name)
                .map(|(_, d)| d.key.clone()),
        )
    }

    #[cfg(not(rv_scanner))]
    fn method(&self, module: String, owner: String, name: &str) -> Key {
        let key = Key::v_Method(module.clone(), owner.clone(), name.into());
        if self.find(&key).is_some() { return key; }
        self.inherited(&module, &owner).into_iter().find(|(_, def)| def.name == name)
            .map(|(_, def)| def.key.clone()).unwrap_or(key)
    }

    #[cfg(rv_scanner)]
    pub fn resolve(&self, doc: &Document, i: usize) -> Option<Key> {
        scanner::rv_editor_resolve(
            i as u64, |i| doc.word(i as usize).to_owned(),
            |i| doc.local_imports.contains_key(&(i as usize)),
            |name| doc.imports.contains_key(&name) && doc.binding_at(&name, i.saturating_sub(2)).is_none(),
            |i| doc.key(i as usize), |i| self.variant_owner(doc, i as usize),
            |i| scanner::RvList::new(self.receivers(doc, i as usize)),
            |ns, owner, name| self.method(ns, owner, &name), |key| self.find(&key).is_some(),
            |key| {
                let (file, def) = self.find(&key)?;
                Some((file.associated(def), file.namespace == doc.namespace || self.public(file, def)))
            },
            |i| self.type_path(doc, i as usize).is_some(),
            |i| record_label(doc, i as usize).map(|pos| pos as u64),
            |pos| self.resolve(doc, pos as usize),
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn resolve(&self, doc: &Document, i: usize) -> Option<Key> {
        if doc.local_imports.contains_key(&i) {
            return doc.key(i);
        }
        if doc.word(i+1) == "." && doc.local_imports.contains_key(&(i+2)) {
            return None;
        }
        if i >= 2 && doc.word(i - 2) == ":" && doc.word(i - 1) == ":" {
            let (ns, ty) = self.variant_owner(doc, i)?;
            let key = Key::v_Variant(ns, ty, doc.word(i).to_owned());
            return self.find(&key).map(|_| key);
        }
        if i >= 2 && doc.word(i - 1) == "." && !doc.imports.contains_key(doc.word(i - 2)) {
            let mut found = self
                .receivers(doc, i - 2)
                .into_iter()
                .filter_map(|(module, owner)| {
                    let field = Key::v_Field(module.clone(), owner.clone(), doc.word(i).to_owned());
                    let method = self.method(module, owner, doc.word(i));
                    let key =
                        if matches!(doc.word(i + 1), "(" | ":") && self.find(&method).is_some() {
                            method
                        } else if self.find(&field).is_some() {
                            field
                        } else {
                            method
                        };
                    let (file, def) = self.find(&key)?;
                    if file.associated(def) != self.type_path(doc, i - 2).is_some() { return None; }
                    (file.namespace == doc.namespace || self.public(file, def)).then_some(key)
                });
            let first = found.next()?;
            return found.next().is_none().then_some(first);
        }
        if let Some(owner) = record_label(doc, i) {
            let (ns, name) = match self.resolve(doc, owner)? {
                Key::v_Item(ns, name) => (ns, name),
                Key::v_Variant(ns, ty, variant) => (ns, format!("{ty}::{variant}")),
                _ => return None,
            };
            let key = Key::v_Field(ns, name, doc.word(i).to_owned());
            let (file, def) = self.find(&key)?;
            return (file.namespace == doc.namespace || self.public(file, def)).then_some(key);
        }
        let mut key = doc.key(i)?;
        if let Key::v_Item(ns, name) = &key {
            if !ns.is_empty() && doc.word(i.saturating_sub(1)) != "." && self.find(&key).is_none() {
                key = Key::v_Item(String::new(), name.clone());
            }
        }
        if let Key::v_Item(ns, name) = &key {
            if ns.is_empty() && self.find(&key).is_none() {
                return Some(Key::v_Api(name.to_owned()));
            }
        }
        Some(key)
    }
}

// Find the type in Record::{ field: value } even when a value earlier
// in the record contains nested calls or another record expression.
#[cfg(rv_scanner)]
fn record_label(doc: &Document, i: usize) -> Option<usize> {
    scanner::rv_editor_record_label(i as u64, |i| doc.word(i as usize).to_owned())
        .map(|i| i as usize)
}

#[cfg(not(rv_scanner))]
fn record_label(doc: &Document, i: usize) -> Option<usize> {
    if i == 0
        || !matches!(doc.word(i - 1), "{" | ",")
        || doc.word(i + 1) != ":"
        || doc.word(i + 2) == ":"
    {
        return None;
    }
    let mut depth = 0usize;
    for j in (0..i).rev() {
        match doc.word(j) {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" if depth != 0 => depth -= 1,
            "{" if j >= 3 && doc.word(j - 1) == ":" && doc.word(j - 2) == ":" => {
                let end = j - 3;
                if doc.word(end) == ">" {
                    return super::features::type_arguments_start(doc, end)?.checked_sub(1);
                }
                return Some(end);
            }
            "(" | "[" | "{" | ";" if depth == 0 => return None,
            _ => (),
        }
    }
    None
}

// Resolve receivers against the current editor buffers, including incomplete
// calls. Limit traversal through aliases and bindings in a malformed buffer.
impl Index {
    #[cfg(rv_scanner)]
    fn declared_type(&self, doc: &Document, pos: usize, depth: usize, steps: String) -> Option<Key> {
        let (pos, steps) = scanner::rv_editor_project_type(
            pos as u64, steps, |i| doc.word(i as usize).to_owned(),
        );
        let name = scanner::rv_editor_declared_name(
            depth as u64, doc.namespace.clone(), pos, |i| doc.word(i as usize).to_owned(),
            |alias| doc.imports.get(&alias).cloned(),
        )?;
        if let Key::v_Api(ref path) = name {
            if steps.is_empty() { return Some(name); }
            let (first, path) = scanner::rv_editor_handle_argument(
                pos, path.clone(), steps, |i| doc.word(i as usize).to_owned(),
            )?;
            return self.declared_type(doc, first as usize, depth + 1, path);
        }
        let (file, item) = self.find(&name)?;
        scanner::rv_editor_declared_type(
            name, depth as u64, item.kind as u64, item.index as u64, item.limit as u64,
            |i| file.word(i as usize).to_owned(),
            |i, level| self.declared_type(file, i as usize, level as usize, steps.clone()),
            |level| self.return_type(file, item, level as usize, steps.clone()),
            steps.clone(),
        )
    }

    #[cfg(not(rv_scanner))]
    fn declared_type(&self, doc: &Document, pos: usize, depth: usize) -> Option<(String, String)> {
        if depth > 32 { return None; }
        let (ns, name) = if let Some((true, module)) = doc.imports.get(doc.word(pos))
            .filter(|_| doc.word(pos + 1) == ".") {
            (module.clone(), doc.word(pos + 2).to_owned())
        } else {
            (doc.namespace.clone(), doc.word(pos).to_owned())
        };
        let key = Key::v_Item(ns.clone(), name.clone());
        let (file, item) = self.find(&key)?;
        match item.kind {
            10 | 23 => Some((ns, name)),
            26 => {
                let equal = (item.index..item.limit).find(|&i| file.word(i) == "=")?;
                self.declared_type(file, equal + 1, depth + 1)
            }
            6 | 12 => self.return_type(file, item, depth + 1),
            _ => None,
        }
    }

    #[cfg(rv_scanner)]
    fn return_type(&self, doc: &Document, item: &Definition, depth: usize, steps: String) -> Option<Key> {
        scanner::rv_editor_return_type(
            depth as u64, item.index as u64, item.limit as u64,
            |i| doc.word(i as usize).to_owned(),
            || match &item.key {
                Key::v_Method(ns, owner, _) => Some(Key::v_Item(ns.clone(), owner.clone())),
                _ => None,
            },
            |i, level| self.declared_type(doc, i as usize, level as usize, steps.clone()),
            steps.clone(),
        )
    }

    #[cfg(not(rv_scanner))]
    fn return_type(&self, doc: &Document, item: &Definition, depth: usize) -> Option<(String, String)> {
        let arrow = (item.index..item.limit).rev()
            .find(|&i| doc.word(i) == "-" && doc.word(i + 1) == ">")?;
        if doc.word(arrow + 2) == "Self" {
            if let Key::v_Method(ns, owner, _) = &item.key {
                return Some((ns.clone(), owner.clone()));
            }
        }
        self.declared_type(doc, arrow + 2, depth + 1)
    }

    #[cfg(rv_scanner)]
    pub fn type_path(&self, doc: &Document, end: usize) -> Option<TraitName> {
        scanner::rv_editor_type_path(
            end as u64, doc.namespace.clone(), |i| doc.word(i as usize).to_owned(),
            |i| super::features::type_arguments_start(doc, i as usize).map(|n| n as u64),
            |pos| scanner::rv_editor_method_owner(doc.definitions.len() as u64, pos, |i| {
                let def = &doc.definitions[i as usize];
                match &def.key {
                    Key::v_Method(ns, owner, _) => Some((def.index as u64, ns.clone(), owner.clone())),
                    _ => None,
                }
            }),
            |i| {
                let key @ Key::v_Item(..) = doc.key(i as usize)? else { return None };
                let (file, item) = self.find(&key)?;
                Some((file.namespace.clone(), item.name.clone(), item.kind as u64, item.public))
            },
        )
    }

    #[cfg(not(rv_scanner))]
    pub fn type_path(&self, doc: &Document, mut end: usize) -> Option<(String, String)> {
        if doc.word(end) == ">" {
            end = super::features::type_arguments_start(doc, end)?.checked_sub(1)?;
        }
        if doc.word(end) == "Self" {
            return doc.definitions.iter().rev().find_map(|def| match &def.key {
                Key::v_Method(ns, ty, _) if def.index < end => Some((ns.clone(), ty.clone())),
                _ => None,
            });
        }
        let key @ Key::v_Item(..) = doc.key(end)? else { return None };
        let (file, item) = self.find(&key)?;
        (matches!(item.kind, 10 | 23) && (item.public || file.namespace == doc.namespace))
            .then(|| (file.namespace.clone(), item.name.clone()))
    }

    // Incomplete editor buffers can contain cycles. Keep module names
    // on each link and visit a common ancestor just once.
    #[cfg(rv_scanner)]
    pub fn trait_bounds(&self, roots: Vec<TraitName>) -> (Vec<TraitName>, BTreeSet<&str>) {
        let mut builtins = BTreeSet::new();
        let names = scanner::rv_editor_trait_walk(scanner::RvList::new(roots), |module, name| {
            let (file, d) = self.find(&Key::v_Item(module, name))?;
            if d.kind != 11 { return None; }
            let (parents, bounds) = file.parents(d);
            builtins.extend(bounds);
            Some(scanner::RvList::new(parents))
        });
        (names.into_vec(), builtins)
    }

    #[cfg(not(rv_scanner))]
    pub fn trait_bounds(&self, mut roots: Vec<TraitName>) -> (Vec<TraitName>, BTreeSet<&str>) {
        let mut names = Vec::new();
        let mut builtins = BTreeSet::new();
        let mut seen = BTreeSet::new();
        roots.reverse();
        while let Some(item) = roots.pop() {
            if !seen.insert(item.clone()) { continue; }
            let key = Key::v_Item(item.0.clone(), item.1.clone());
            let Some((file, d)) = self.find(&key) else { continue };
            if d.kind != 11 { continue; }
            names.push(item);
            let (parents, bounds) = file.parents(d);
            roots.extend(parents.into_iter().rev());
            builtins.extend(bounds);
        }
        (names, builtins)
    }

    // Walk from invalid parents to their children once per completion
    // request. This also excludes any choice that would create a cycle.
    #[cfg(rv_scanner)]
    pub fn excluded_traits(
        &self, owner: Option<TraitName>, active: &BTreeSet<&str>,
    ) -> BTreeSet<TraitName> {
        let mut traits = self.files.values().flat_map(|file| {
            file.definitions.iter().filter(|d| d.kind == 11).map(move |d| (file, d))
        });
        let active = scanner::RvList::new(active.iter().map(|s| (*s).to_owned()).collect());
        scanner::rv_editor_trait_exclusions(owner, active, || {
            let (file, d) = traits.next()?;
            let (parents, bounds) = file.parents(d);
            Some((
                (file.namespace.clone(), d.name.clone()),
                scanner::RvList::new(parents),
                scanner::RvList::new(bounds.into_iter().map(str::to_owned).collect()),
            ))
        }).into_vec().into_iter().collect()
    }

    #[cfg(not(rv_scanner))]
    pub fn excluded_traits(
        &self, owner: Option<TraitName>, active: &BTreeSet<&str>,
    ) -> BTreeSet<TraitName> {
        let mut result = BTreeSet::new();
        if owner.is_none() && active.is_empty() { return result; }
        let mut pending: Vec<_> = owner.into_iter().collect();
        let mut children = BTreeMap::<TraitName, Vec<TraitName>>::new();
        for file in self.files.values() {
            for d in file.definitions.iter().filter(|d| d.kind == 11) {
                let (parents, bounds) = file.parents(d);
                let name = (file.namespace.clone(), d.name.clone());
                for parent in parents {
                    children.entry(parent).or_default().push(name.clone());
                }
                if bounds.iter().any(|bound| active.iter().any(|current| {
                    super::super::obligations::conflicts_with(current, bound)
                })) {
                    pending.push(name);
                }
            }
        }
        while let Some(item) = pending.pop() {
            if result.insert(item.clone()) {
                if let Some(next) = children.remove(&item) {
                    pending.extend(next);
                }
            }
        }
        result
    }

    #[cfg(rv_scanner)]
    pub fn receivers(&self, doc: &Document, end: usize) -> Vec<TraitName> {
        self.member_receivers(doc, end).0
    }

    // Keep SDK record identity when a project function, alias or field
    // names a library type. Only project items take part in trait lookup.
    #[cfg(rv_scanner)]
    pub fn member_receivers(&self, doc: &Document, end: usize) -> (Vec<TraitName>, Option<String>) {
        let concrete = match self.receiver(doc, end, 0, String::new()) {
            Some(Key::v_Item(ns, owner)) => Some((ns, owner)),
            Some(Key::v_Api(name)) => return (vec![], Some(name)),
            _ => None,
        };
        let is_trait = |ns, name| {
            self.find(&Key::v_Item(ns, name)).is_some_and(|(_, d)| d.kind == 11)
        };
        let receivers = scanner::rv_editor_receivers(
            concrete, is_trait,
            || doc.binding_at(doc.word(end), end).map(|d| d.index as u64),
            doc.definitions.len() as u64,
            |i| {
                let d = &doc.definitions[i as usize];
                (d.kind as u64, d.index as u64, d.limit as u64)
            },
            |i| doc.word(i as usize).to_owned(),
            |i| {
                let Key::v_Item(ns, name) = doc.key(i as usize)? else { return None };
                is_trait(ns.clone(), name.clone()).then_some((ns, name))
            },
            |roots| scanner::RvList::new(self.trait_bounds(roots.into_vec()).0),
        ).into_vec();
        (receivers, None)
    }

    #[cfg(not(rv_scanner))]
    pub fn receivers(&self, doc: &Document, end: usize) -> Vec<(String, String)> {
        if let Some(concrete) = self.receiver(doc, end, 0) {
            if self.find(&Key::v_Item(concrete.0.clone(), concrete.1.clone())).is_some_and(|(_, d)| d.kind == 11) {
                return self.trait_bounds(vec![concrete]).0;
            }
            return vec![concrete];
        }
        // A generic parameter can promise methods through several traits.
        let Some(binding) = doc.binding_at(doc.word(end), end) else { return vec![] };
        let param = doc.word(binding.index.saturating_sub(1));
        let Some(decl) = doc.definitions.iter().rev().find(|d|
            matches!(d.kind, 6 | 12) && d.index < binding.index && d.limit > binding.index
        ) else { return vec![] };
        let mut result = Vec::new();
        let predicates = (binding.index..decl.limit).find(|&i| doc.word(i) == "where");
        for first in (decl.index + 1..binding.index).chain(predicates.unwrap_or(decl.limit)..decl.limit) {
            if doc.word(first) != param || doc.word(first + 1) != ":" || doc.word(first + 2) == ":" {
                continue;
            }
            let mut i = first + 2;
            while i < decl.limit {
                if doc.word(i + 1) == "." { i += 2; }
                if let Some(Key::v_Item(ns, name)) = doc.key(i) {
                    if self.find(&Key::v_Item(ns.clone(), name.clone())).is_some_and(|(_, d)| d.kind == 11) {
                        result.push((ns, name));
                    }
                }
                if doc.word(i + 1) != "+" { break; }
                i += 2;
            }
        }
        self.trait_bounds(result).0
    }

    #[cfg(rv_scanner)]
    fn sdk_signature(&self, doc: &Document, i: usize) -> Option<(String, String)> {
        // Only resolve a direct SDK call here. Following an
        // arbitrary method would restart receiver inference.
        if i > 0 && doc.word(i - 1) == "." && (i < 2
            || i >= 3 && doc.word(i - 3) == "."
            || !doc.imports.contains_key(doc.word(i - 2))
            || doc.binding_at(doc.word(i - 2), i - 2).is_some())
        {
            return None;
        }
        let Key::v_Api(name) = self.resolve(doc, i)? else { return None };
        let (params, types) = super::super::semantic_types::editor_signature_types(&name)?;
        Some((params.unwrap_or_default().to_owned(), types.to_owned()))
    }

    #[cfg(rv_scanner)]
    pub fn result_source(&self, doc: &Document, callee: u64, close: u64, steps: String,
                         signature: Option<String>) -> Option<(u64, String)> {
        let types = match signature {
            Some(types) => types,
            None => self.sdk_signature(doc, callee as usize)?.1,
        };
        scanner::rv_editor_result_source(
            callee, close, steps, types,
            |i| doc.word(i as usize).to_owned(),
            |i| doc.callback_headers.get(&(i as usize)).map(|&start| start as u64),
        )
    }

    #[cfg(rv_scanner)]
    pub fn callback_source(&self, doc: &Document, at: usize) -> Option<scanner::rv_EditorCallback> {
        let (&close, &open) = doc.callback_headers.range(at..).next()?;
        if open >= at { return None; }
        scanner::rv_editor_callback_source(
            at as u64, close as u64,
            |i| doc.word(i as usize).to_owned(),
            |i| doc.callback_headers.get(&(i as usize)).map(|&start| start as u64),
            |i| self.sdk_signature(doc, i as usize).map(|(_, types)| types),
        )
    }

    #[cfg(rv_scanner)]
    fn receiver(&self, doc: &Document, end: usize, depth: usize, steps: String) -> Option<Key> {
        scanner::rv_editor_receiver(
            end as u64, depth as u64, doc.namespace.clone(),
            |i| doc.word(i as usize).to_owned(),
            |i| super::features::type_arguments_start(doc, i as usize).map(|n| n as u64),
            |i| self.type_path(doc, i as usize),
            |name| doc.imports.contains_key(&name),
            |i, level, path| self.declared_type(doc, i as usize, level as usize, path),
            |i, level, path| self.receiver(doc, i as usize, level as usize, path),
            |module, owner, name, level, path| {
                let key = self.method(module.clone(), owner.clone(), &name);
                let (file, item) = self.find(&key)?;
                scanner::rv_editor_method_return(
                    module, owner, item.limit as u64,
                    |i| file.word(i as usize).to_owned(),
                    || self.return_type(file, item, level as usize, path.clone()),
                    path.clone(),
                )
            },
            |module, owner, name, level, path| {
                let (file, field) = self.find(&Key::v_Field(module, owner, name))?;
                self.type_before(file, field.index, level as usize, path)
            },
            |i| {
                let binding = doc.binding_at(doc.word(i as usize), i as usize)?;
                let local = binding.name == "self";
                let owner = if local { binding.detail.split_whitespace().next().map(str::to_owned) } else { None };
                Some((binding.index as u64, local, owner))
            },
            |i| doc.initializer_last(i as usize).map(|j| j as u64),
            |i, level, path| self.type_before(doc, i as usize, level as usize, path),
            |i| matches!(self.resolve(doc, i as usize), Some(Key::v_Api(_))),
            |i| self.callback_source(doc, i as usize),
            |i| self.sdk_signature(doc, i as usize),
            |i, close, path, types| self.result_source(doc, i, close, path, Some(types)),
            |owner, name| super::super::semantic_types::editor_field_type(&owner, &name)
                .map(|(ty, single)| (ty.to_owned(), single)),
            steps,
        )
    }

    #[cfg(not(rv_scanner))]
    fn receiver(&self, doc: &Document, mut end: usize, depth: usize) -> Option<(String, String)> {
        if depth > 32 { return None; }
        if let Some(ty) = self.type_path(doc, end) { return Some(ty); }
        if doc.word(end) == ")" {
            let mut level = 1;
            while level > 0 {
                end = end.checked_sub(1)?;
                match doc.word(end) {
                    ")" => level += 1,
                    "(" => level -= 1,
                    _ => (),
                }
            }
            end = end.checked_sub(1)?;
            if doc.word(end) == ">" {
                end = super::features::type_arguments_start(doc, end)?.checked_sub(1)?;
            }
            if end >= 2 && doc.word(end - 1) == "." {
                if doc.imports.contains_key(doc.word(end - 2)) {
                    return self.declared_type(doc, end - 2, depth);
                }
                let (module, owner) = self.receiver(doc, end - 2, depth + 1)?;
                let key = self.method(module.clone(), owner.clone(), doc.word(end));
                let (file, method) = self.find(&key)?;
                if method.limit > 0 && file.word(method.limit - 1) == "Self" {
                    return Some((module, owner));
                }
                return self.return_type(file, method, depth);
            }
        }
        if end >= 2 && doc.word(end - 1) == "." {
            if doc.imports.contains_key(doc.word(end - 2)) {
                return self.declared_type(doc, end - 2, depth + 1);
            }
            let (module, owner) = self.receiver(doc, end - 2, depth + 1)?;
            let key = Key::v_Field(module, owner, doc.word(end).to_owned());
            let (file, field) = self.find(&key)?;
            return self.type_before(file, field.index, depth + 1);
        }
        let Some(binding) = doc.binding_at(doc.word(end), end) else {
            return self.declared_type(doc, end, depth);
        };
        let i = binding.index;
        if binding.name == "self" {
            return Some((doc.namespace.clone(), binding.detail.split_whitespace().next()?.into()));
        }
        match doc.word(i + 1) {
            ":" => self.declared_type(doc, i + 2, depth),
            "=" if i > 0 && matches!(doc.word(i - 1), "let" | "mut") => {
                let start = i + 2;
                if let Some(last) = doc.initializer_last(i).filter(|&j| j >= start && j < end) {
                    if doc.word(last) == ")" || last > start && doc.word(last - 1) == "." {
                        return self.receiver(doc, last, depth + 1);
                    }
                }
                self.declared_type(doc, start, depth).or_else(|| self.receiver(doc, start, depth + 1))
            }
            _ => self.type_before(doc, i, depth),
        }
    }

    #[cfg(rv_scanner)]
    fn type_before(&self, doc: &Document, i: usize, depth: usize, steps: String) -> Option<Key> {
        let pos = scanner::rv_editor_type_before(i as u64, |n| doc.word(n as usize).to_owned())?;
        self.declared_type(doc, pos as usize, depth, steps)
    }

    #[cfg(not(rv_scanner))]
    fn type_before(&self, doc: &Document, i: usize, depth: usize) -> Option<(String, String)> {
        let mut pos = i.checked_sub(1)?;
        if doc.word(pos) == ">" {
            let mut nested = 1;
            while nested > 0 {
                pos = pos.checked_sub(1)?;
                match doc.word(pos) {
                    ">" => nested += 1,
                    "<" => nested -= 1,
                    _ => (),
                }
            }
            pos = pos.checked_sub(1)?;
        }
        if pos >= 2 && doc.word(pos - 1) == "." {
            pos -= 2;
        }
        self.declared_type(doc, pos, depth)
    }
}
