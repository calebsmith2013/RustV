// SPDX-License-Identifier: GPL-3.0-only
//! RustV's opt-in native profile preserves Cargo ABIs, moves, lifetimes and
//! macro tokens. Source edits use syntax node spans, never substring matches.
use crate::project_headers;
use proc_macro2::Span;
use std::ops::Range;
use syn::{
    spanned::Spanned,
    visit::{self, Visit},
    Expr, ExprCall, ExprMethodCall, ExprPath, Ident, Macro, Pat, Path, Type,
};

pub const HEADER: &str = "use rust native;\n";

#[derive(Clone, Copy)]
enum Origin {
    Anchor(usize),
    // "type trivia name" becomes "name : trivia type". Both identifiers
    // may be identical or occur inside one another, so use exact offsets.
    Declaration { name: usize, ty: usize },
}

struct Change {
    range: Range<usize>,
    value: String,
    origin: Origin,
}

#[derive(Default)]
pub struct Changes(Vec<Change>);

struct Applied {
    output: Range<usize>,
    source: Range<usize>,
    origin: Origin,
}

// Edits are recorded only when the Cargo frontend has a diagnostic to
// relocate. Unchanged regions remain byte-exact, including Unicode and CRLF.
#[derive(Default)]
pub struct EditMap(Vec<Applied>);

impl EditMap {
    fn original(&self, at: usize) -> usize {
        let previous = self.0.partition_point(|edit| edit.output.start <= at);
        let Some(index) = previous.checked_sub(1) else {
            return at;
        };
        let Applied {
            output,
            source,
            origin,
        } = &self.0[index];
        if at >= output.end {
            return source.end + (at - output.end);
        }
        match *origin {
            Origin::Anchor(start) => start,
            Origin::Declaration { name, ty } => {
                let offset = at - output.start;
                if offset <= name {
                    source.end - name + offset
                } else if at >= output.end - ty {
                    source.start + (at - (output.end - ty))
                } else {
                    source.start + ty + (offset - name - 1)
                }
            }
        }
    }
}

#[derive(Default)]
pub struct NativeMap {
    prefix: usize,
    headers: EditMap,
    expressions: EditMap,
}

impl NativeMap {
    pub fn original(&self, at: usize) -> usize {
        if at < self.prefix {
            return HEADER.len() + at;
        }
        let intermediate = self.expressions.original(at - self.prefix);
        HEADER.len() + self.prefix + self.headers.original(intermediate)
    }
}

impl Changes {
    pub fn edit(&mut self, range: Range<usize>, value: impl Into<String>) {
        let start = range.start;
        self.anchor(range, value, start);
    }

    fn anchor(&mut self, range: Range<usize>, value: impl Into<String>, at: usize) {
        self.0.push(Change {
            range,
            value: value.into(),
            origin: Origin::Anchor(at),
        });
    }

    pub fn declaration(&mut self, source: &str, ty: Range<usize>, name: Range<usize>) {
        let trivia = &source[ty.end..name.start];
        let value = format!("{}:{trivia}{}", &source[name.clone()], &source[ty.clone()]);
        self.0.push(Change {
            range: ty.start..name.end,
            value,
            origin: Origin::Declaration {
                name: name.len(),
                ty: ty.len(),
            },
        });
    }

    pub fn apply(self, source: &str) -> Result<String, String> {
        self.apply_mapped(source, None)
    }

    pub fn apply_mapped(
        mut self,
        source: &str,
        mut map: Option<&mut EditMap>,
    ) -> Result<String, String> {
        // Stable order matters for nested calls with a shared left endpoint.
        self.0
            .sort_by_key(|edit| (edit.range.start, edit.range.end));
        let mut result = String::with_capacity(source.len());
        let mut offset = 0;
        for Change {
            range,
            value,
            origin,
        } in self.0
        {
            let before = source
                .get(offset..range.start)
                .ok_or_else(|| format!("overlapping source edits at byte {}", range.start))?;
            result.push_str(before);
            if let Some(map) = map.as_deref_mut() {
                map.0.push(Applied {
                    output: result.len()..result.len() + value.len(),
                    source: range.clone(),
                    origin,
                });
            }
            result.push_str(&value);
            offset = range.end;
        }
        result.push_str(source.get(offset..).ok_or("invalid source span")?);
        Ok(result)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Direction {
    Import,
    Lower,
}

use Direction::{Import, Lower};

const TYPES: &[(&str, &str)] = &[
    ("u64", "int"),
    ("String", "text"),
    ("Vec", "list"),
    ("Option", "option"),
    ("Result", "result"),
    ("BTreeMap", "map"),
    ("BTreeSet", "set"),
];
const VARIANTS: &[(&str, &str)] = &[("Ok", "ok"), ("Err", "err"), ("Some", "some")];
const METHODS: &[(&str, usize)] = &[
    ("len", 0),
    ("is_empty", 0),
    ("push", 1),
    ("pop", 0),
    ("is_some", 0),
    ("is_none", 0),
    ("is_ok", 0),
    ("is_err", 0),
    ("unwrap_or", 1),
    ("ok_or", 1),
    ("clear", 0),
];

struct Rewrite<'a> {
    source: &'a str,
    direction: Direction,
    edits: Changes,
}

fn bare(path: &Path) -> Option<&Ident> {
    (path.leading_colon.is_none() && path.segments.len() == 1).then(|| &path.segments[0].ident)
}

impl Rewrite<'_> {
    fn replace(&mut self, span: Span, word: impl Into<String>) {
        self.edits.edit(span.byte_range(), word);
    }

    fn name(&mut self, ident: &Ident, table: &[(&str, &str)]) {
        let name = ident.to_string();
        for &(rust, native) in table {
            if self.direction == Import && name == rust {
                self.replace(ident.span(), native);
                return;
            }
            if self.direction == Lower && name == native {
                self.replace(ident.span(), rust);
                return;
            }
            if self.escaped(ident, native) {
                return;
            }
        }
    }

    // A user function or type with a native spelling keeps its original
    // identity. Raw identifiers explicitly select the Rust spelling.
    fn escaped(&mut self, ident: &Ident, native: &str) -> bool {
        let name = ident.to_string();
        if self.direction == Import && name == native {
            self.replace(ident.span(), format!("r#{name}"));
            true
        } else if self.direction == Lower && name.strip_prefix("r#") == Some(native) {
            self.replace(ident.span(), native);
            true
        } else {
            false
        }
    }

    fn method(&mut self, call: &ExprMethodCall) {
        if call.turbofish.is_some() || !call.attrs.is_empty() {
            return;
        }
        let name = call.method.to_string();
        if !METHODS.contains(&(name.as_str(), call.args.len())) {
            return;
        }
        let receiver = call.receiver.span().byte_range();
        let end = call.paren_token.span.open().byte_range().end;
        // Leave trivia-bearing member access in its native form.
        if self.source.get(receiver.end..end) != Some(format!(".{name}(").as_str()) {
            return;
        }
        self.edits
            .edit(receiver.start..receiver.start, format!("{name}("));
        self.edits.edit(
            receiver.end..end,
            if call.args.is_empty() { "" } else { ", " },
        );
    }

    fn lower_call(&mut self, call: &ExprCall, ident: &Ident) {
        let name = ident.to_string();
        let start = ident.span().byte_range().start;
        let end = call.paren_token.span.close().byte_range().end;
        if name == "none" && call.args.is_empty() {
            self.edits.edit(start..end, "None");
            return;
        }
        let Some(first) = call.args.first() else {
            return;
        };
        let range = first.span().byte_range();
        // Unary, infix and control-flow values need parentheses when they
        // become the receiver of a postfix operation.
        let parens = matches!(
            first,
            Expr::Assign(_)
                | Expr::Binary(_)
                | Expr::Break(_)
                | Expr::Cast(_)
                | Expr::Closure(_)
                | Expr::Let(_)
                | Expr::Range(_)
                | Expr::RawAddr(_)
                | Expr::Reference(_)
                | Expr::Return(_)
                | Expr::Unary(_)
                | Expr::Yield(_)
        );
        let (open, close) = if parens { ("(", ")") } else { ("", "") };
        if name == "await_rust" && call.args.len() == 1 {
            self.edits.edit(start..range.start, open);
            self.edits
                .anchor(range.end..end, format!("{close}.await"), start);
            return;
        }
        if !METHODS.contains(&(name.as_str(), call.args.len() - 1)) {
            return;
        }
        self.edits.edit(start..range.start, open);
        if let Some(comma) = call
            .args
            .pairs()
            .next()
            .and_then(|pair| pair.into_tuple().1)
        {
            let separator = comma.span().byte_range().end;
            // Consume only the single space added when lifting the receiver.
            // The original argument may begin with comments or a line break.
            let after =
                separator + usize::from(self.source.as_bytes().get(separator) == Some(&b' '));
            self.edits
                .anchor(range.end..after, format!("{close}.{name}("), start);
        } else {
            self.edits
                .anchor(range.end..range.end, format!("{close}.{name}("), start);
        }
    }
}

impl<'ast> Visit<'ast> for Rewrite<'_> {
    fn visit_type(&mut self, ty: &'ast Type) {
        if let Type::Path(path) = ty {
            if path.qself.is_none() {
                if let Some(name) = bare(&path.path) {
                    self.name(name, TYPES);
                }
            }
        }
        visit::visit_type(self, ty);
    }

    fn visit_expr_path(&mut self, path: &'ast ExprPath) {
        if self.direction == Import && path.qself.is_none() && path.path.is_ident("None") {
            self.replace(path.path.span(), "none()");
        }
        visit::visit_expr_path(self, path);
    }

    fn visit_pat(&mut self, pat: &'ast Pat) {
        match pat {
            Pat::Ident(p)
                if self.direction == Import
                    && p.ident == "None"
                    && p.by_ref.is_none()
                    && p.mutability.is_none()
                    && p.subpat.is_none() =>
            {
                self.replace(p.ident.span(), "none()");
            }
            Pat::TupleStruct(p) if p.qself.is_none() => {
                if let Some(name) = bare(&p.path) {
                    if self.direction == Lower && name == "none" && p.elems.is_empty() {
                        self.edits.edit(
                            name.span().byte_range().start
                                ..p.paren_token.span.close().byte_range().end,
                            "None",
                        );
                    } else if !self.escaped(name, "none") {
                        self.name(name, VARIANTS);
                    }
                }
            }
            _ => {}
        }
        visit::visit_pat(self, pat);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(target) = &*call.func {
            if let Some(name) = target.path.get_ident() {
                if !self.escaped(name, "none")
                    && !self.escaped(name, "await_rust")
                    && !METHODS.iter().any(|(native, _)| self.escaped(name, native))
                {
                    self.name(name, VARIANTS);
                    if self.direction == Lower {
                        self.lower_call(call, name);
                    }
                }
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if self.direction == Import {
            self.method(call);
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_await(&mut self, item: &'ast syn::ExprAwait) {
        if self.direction == Import && item.attrs.is_empty() {
            let base = item.base.span().byte_range();
            let end = item.await_token.span().byte_range().end;
            if self.source.get(base.end..end) == Some(".await") {
                self.edits.edit(base.start..base.start, "await_rust(");
                self.edits.edit(base.end..end, ")");
            }
        }
        visit::visit_expr_await(self, item);
    }

    fn visit_macro(&mut self, item: &'ast Macro) {
        if let Some(name) = item.path.get_ident() {
            self.name(name, &[("vec", "list")]);
        }
        // Macro arguments are opaque token trees, not necessarily Rust.
    }

    fn visit_attribute(&mut self, _: &'ast syn::Attribute) {}
}

pub fn syntax_error(error: syn::Error) -> String {
    let pos = error.span().start();
    format!("{}:{}: {error}", pos.line, pos.column + 1)
}

fn parse(source: &str) -> Result<syn::File, String> {
    syn::parse_str(source).map_err(syntax_error)
}

fn body(
    source: &str,
    file: &syn::File,
    direction: Direction,
    map: Option<&mut EditMap>,
) -> Result<String, String> {
    let mut visitor = Rewrite {
        source,
        direction,
        edits: Changes::default(),
    };
    visitor.visit_file(file);
    visitor.edits.apply_mapped(source, map)
}

// Preserve BOMs and executable script preambles without offsetting spans.
fn parts(source: &str) -> (&str, &str) {
    let code = source.strip_prefix('\u{feff}').unwrap_or(source);
    let code = if code.starts_with("#!") && !code.starts_with("#![") {
        code.split_once('\n').map_or("", |(_, b)| b)
    } else {
        code
    };
    (&source[..source.len() - code.len()], code)
}

pub fn lower(source: &str) -> Result<String, String> {
    lower_mapped(source, None)
}

pub fn lower_mapped(source: &str, map: Option<&mut NativeMap>) -> Result<String, String> {
    lower_checked(source, map, None)
}

// A successful import must lower to the exact original bytes. The body
// and its tree are valid only within this single module on this thread.
struct RoundTrip<'a> {
    original: &'a str,
    body: &'a str,
    tree: syn::File,
}

fn lower_checked(
    source: &str,
    mut map: Option<&mut NativeMap>,
    prior: Option<RoundTrip<'_>>,
) -> Result<String, String> {
    let text = source
        .strip_prefix(HEADER)
        .ok_or("expected 'use rust native;'")?;
    let (prefix, code) = parts(text);
    let declarations = project_headers::lower(code, map.as_deref_mut().map(|m| &mut m.headers))?;
    let original = prior.as_ref().map(|p| p.original);
    let file = match prior {
        Some(p) if p.body == declarations => p.tree,
        _ => parse(&declarations)?,
    };
    let text = body(
        &declarations,
        &file,
        Lower,
        map.as_deref_mut().map(|m| &mut m.expressions),
    )?;
    drop(file);
    // Both the original and the declarations have already parsed. Always
    // validate new output, including unexpected changes on a round trip.
    if text != declarations && Some(text.as_str()) != original {
        parse(&text)?;
    }
    if let Some(map) = map {
        map.prefix = prefix.len();
    }
    Ok(format!("{prefix}{text}"))
}

pub fn import(source: &str) -> Result<String, String> {
    import_pair(source).map(|(native, _)| native)
}

/// Return the actual output of the round-trip check alongside the translation.
pub fn import_pair(source: &str) -> Result<(String, String), String> {
    let (prefix, code) = parts(source);
    let mut tree = parse(code)?;
    let text = body(code, &tree, Import, None)?;
    if text != code {
        drop(tree);
        tree = parse(&text)?;
    }
    let native = project_headers::import(&text, &tree)?;
    let output = format!("{HEADER}{prefix}{native}");
    let prior = RoundTrip {
        original: code,
        body: &text,
        tree,
    };
    let rebuilt = lower_checked(&output, None, Some(prior))?;
    if rebuilt != source {
        let offset = rebuilt
            .bytes()
            .zip(source.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| rebuilt.len().min(source.len()));
        let line = source.as_bytes()[..offset]
            .iter()
            .filter(|c| **c == b'\n')
            .count()
            + 1;
        return Err(format!(
            "line {line}: native import changed source on round trip"
        ));
    }
    Ok((output, rebuilt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_checks_unchanged_and_rewritten_syntax() {
        for input in [
            "\u{feff}#!/usr/bin/env example\n// λ\nfn first(n: u32) -> u32 { n }\n",
            "fn count(text: &[u8]) -> usize { text.len() }\n",
            "fn f(x: u64) -> Option<u64> { Some(x) }\n",
            "// An empty module.\r\n",
        ] {
            let imported = import(input).unwrap();
            assert_eq!(lower(&imported).unwrap(), input);
            let mut map = NativeMap::default();
            assert_eq!(lower_mapped(&imported, Some(&mut map)).unwrap(), input);
        }
    }

    #[test]
    fn differing_declarations_cannot_reuse_spans() {
        let earlier = "fn original() {}";
        for current in [
            "fn changed(text s) -> usize { len(s) }",
            "fn changed() { let result = ; }",
        ] {
            let native = format!("{HEADER}{current}");
            let prior = RoundTrip {
                original: earlier,
                body: earlier,
                tree: parse(earlier).unwrap(),
            };
            assert_eq!(lower_checked(&native, None, Some(prior)), lower(&native));
        }
    }

    #[test]
    fn nested_calls_and_byte_spans() {
        let original = r#"//! 世界
struct Boxed<'a> { pub(crate) names: Vec<&'a str>, label: String }
fn number(mut x: Vec<String>, y: Option<u64>) -> Result<u64, String> {
    x.push(
        // Preserve whitespace and comments between arguments.
        String::from("x.is_empty()\n"),
    );
    if x.is_empty() { return Err("雪".into()); }
    match y { None => Ok(x.pop().unwrap_or("".into()).len() as u64), Some(n) => Ok(n) }
}
"#;
        let port = import(original).unwrap();
        assert!(port.contains("fn number(mut list<text> x, option<int> y) -> result<int, text>"));
        assert!(port.contains("pub(crate) list<&'a str> names"));
        assert!(port.contains("if is_empty(x) { return err("));
        assert!(port.contains("none() => ok(len(unwrap_or(pop(x),"));
        assert_eq!(lower(&port).unwrap(), original);
    }

    #[test]
    fn preserved_native_contracts() {
        let original = r#"#!/path/to/runner
#![allow(dead_code)]
macro_rules! emit { () => { fn name(x: Vec<u64>) -> usize { x.len() } }; }
trait Reader<T: Copy> { fn read<'s>(&'s self, key: usize) -> Option<&'s T>; }
unsafe extern "C" { fn f(fmt: *const i8, ...); }
pub unsafe extern "C" fn foo(fmt: *const u8, mut args: ...) -> i32 { 0 }
struct Table<T> where T: Clone { items: Vec<T> }
fn len(x: u64) -> u64 { x }
async fn sum<T: Fn(u64) -> u64>(f: T, word: &str) -> u64 {
    len(f(wait(word).await))
}
"#;
        let port = import(original).unwrap();
        assert!(port.contains("fn foo(*const u8 fmt, mut args: ...)"));
        assert!(port.contains("fn read<'s>(&'s self, usize key) -> option<&'s T>"));
        assert!(port.contains("r#len(f(await_rust(wait(word))))"));
        assert!(port.contains("fn name(x: Vec<u64>)"));
        assert_eq!(lower(&port).unwrap(), original);
    }

    #[test]
    fn offsets_follow_moves_and_replacements() {
        let source = "use rust native;\n#!/bin/rustv\nfn f(list<Missing> /* 🥥 */ i, int int) -> int { len(i) }\r\n";
        let mut map = NativeMap::default();
        let out = lower_mapped(source, Some(&mut map)).unwrap();
        for (generated, original) in [
            ("#!/bin", "#!/bin"),
            ("f(", "f("),
            ("i:", "i,"),
            ("🥥", "🥥"),
            ("Vec", "list"),
            ("Missing", "Missing"),
            ("int:", "int)"),
            ("u64)", "int int"),
            ("u64 {", "int {"),
            ("i.len", "i) }"),
            ("len", "len(i)"),
            ("\r\n", "\r\n"),
        ] {
            assert_eq!(
                map.original(out.find(generated).unwrap()),
                source.find(original).unwrap(),
                "{generated}"
            );
        }
    }

    #[test]
    fn editing_typed_native_sources() {
        let text = "use rust native;\nfn f(list<int> xs) -> usize { len(&xs) }";
        assert_eq!(
            lower(text).unwrap(),
            "fn f(xs: Vec<u64>) -> usize { (&xs).len() }"
        );
        assert!(lower("fn f() {}").is_err());
        assert!(lower("use rust native;\nfn f(int n {").is_err());
        assert!(import("fn incomplete(x: i32) {").is_err());
    }
}
