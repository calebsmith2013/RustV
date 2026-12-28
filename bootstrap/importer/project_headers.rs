// SPDX-License-Identifier: GPL-3.0-only
//! Type-first parameters and named record fields. Types use the native
//! profile's full grammar, including lifetimes, associated types and bounds.
use crate::project_syntax::{syntax_error, Changes};
use proc_macro2::{Delimiter, Group, Span, TokenStream, TokenTree};
use syn::{
    parse::{ParseStream, Parser},
    spanned::Spanned,
    visit::{self, Visit},
    Attribute, Field, FnArg, Ident, Pat, Signature, Token, Type, Visibility,
};

struct Declarations<'a> {
    source: &'a str,
    edits: Changes,
}

impl Declarations<'_> {
    fn typed(&mut self, name: Span, ty: &Type) {
        let name = name.byte_range();
        let ty = ty.span().byte_range();
        if self.source.get(name.end..ty.start) == Some(": ") {
            self.edits.edit(
                name.start..ty.end,
                format!("{} {}", &self.source[ty], &self.source[name]),
            );
        }
    }
}

impl<'ast> Visit<'ast> for Declarations<'_> {
    fn visit_signature(&mut self, signature: &'ast Signature) {
        for input in &signature.inputs {
            if let FnArg::Typed(param) = input {
                match &*param.pat {
                    Pat::Ident(p) if p.by_ref.is_none() && p.subpat.is_none() => {
                        self.typed(p.ident.span(), &param.ty);
                    }
                    Pat::Wild(p) => self.typed(p.underscore_token.span, &param.ty),
                    _ => {}
                }
            }
        }
        // Nested function types use the original ABI's parameter order.
    }

    // Structs, unions and enum variants share the same field grammar.
    // Unnamed tuple slots have no identifier to move.
    fn visit_field(&mut self, field: &'ast Field) {
        if let Some(name) = &field.ident {
            self.typed(name.span(), &field.ty);
        }
        visit::visit_field(self, field);
    }

    fn visit_attribute(&mut self, _: &'ast Attribute) {}
}

pub fn import(source: &str, file: &syn::File) -> Result<String, String> {
    let mut visitor = Declarations {
        source,
        edits: Changes::default(),
    };
    visitor.visit_file(file);
    visitor.edits.apply(source)
}

fn typed(input: ParseStream<'_>, field: bool) -> syn::Result<(Span, Span)> {
    input.call(Attribute::parse_outer)?;
    if field {
        input.parse::<Visibility>()?;
    } else {
        input.parse::<Option<Token![mut]>>()?;
    }
    let ty = input.parse::<Type>()?;
    let name = if !field && input.peek(Token![_]) {
        input.parse::<Token![_]>()?.span
    } else {
        input.parse::<Ident>()?.span()
    };
    if !(input.is_empty() || input.peek(Token![,])) {
        return Err(input.error("expected ',' or end of declaration"));
    }
    Ok((ty.span(), name))
}

fn parameters(group: &Group, field: bool, source: &str, edits: &mut Changes) -> syn::Result<()> {
    let parser = |input: ParseStream<'_>| {
        while !input.is_empty() {
            // Receivers, complex patterns and ABI declarations may keep their
            // Rust syntax. A trailing comma belongs to the list, not the type.
            let fork = input.fork();
            if let Ok((ty, name)) = typed(&fork, field) {
                use syn::parse::discouraged::Speculative;
                input.advance_to(&fork);
                let ty = ty.byte_range();
                let name = name.byte_range();
                edits.declaration(source, ty, name);
            } else if field {
                input.call(Field::parse_named)?;
            } else if input.peek(Token![...]) {
                input.parse::<Token![...]>()?;
            } else if named_variadic(input) {
                input.call(Pat::parse_single)?;
                input.parse::<Token![:]>()?;
                input.parse::<Token![...]>()?;
            } else {
                input.parse::<FnArg>()?;
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(())
    };
    parser.parse2(group.stream())
}

fn named_variadic(input: ParseStream<'_>) -> bool {
    let fork = input.fork();
    fork.call(Pat::parse_single).is_ok()
        && fork.parse::<Token![:]>().is_ok()
        && fork.peek(Token![...])
}

fn punct(token: Option<&TokenTree>, ch: char) -> bool {
    matches!(token, Some(TokenTree::Punct(c)) if c.as_char() == ch)
}

// Skip bounds between an item name and its fields. Angles hide grouped
// constants, and a macro in a bound can itself take a brace group.
fn record_body(tokens: &[TokenTree], mut cursor: usize) -> Option<usize> {
    if !matches!(tokens.get(cursor), Some(TokenTree::Ident(word)) if word == "where") {
        return Some(cursor);
    }
    let mut depth = 0usize;
    loop {
        let item = tokens.get(cursor)?;
        if punct(Some(item), ';') { return None; }
        if punct(Some(item), '<') {
            depth += 1;
        } else if punct(Some(item), '>') && !punct(tokens.get(cursor - 1), '-') {
            depth = depth.saturating_sub(1);
        }
        if depth == 0 && !punct(tokens.get(cursor - 1), '!')
            && matches!(item, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace)
        {
            return Some(cursor);
        }
        cursor += 1;
    }
}

fn header(tokens: &[TokenTree], field: bool) -> Option<usize> {
    if !matches!(tokens.get(1), Some(TokenTree::Ident(_))) {
        return None;
    }
    let mut cursor = 2;
    // Groups are already balanced by the token lexer. Only generic brackets
    // need tracking here. A function pointer's arrow does not close a bound.
    if punct(tokens.get(cursor), '<') {
        let mut depth = 1;
        cursor += 1;
        while depth > 0 {
            let token = tokens.get(cursor)?;
            if punct(Some(token), '<') {
                depth += 1;
            } else if punct(Some(token), '>') && !punct(tokens.get(cursor - 1), '-') {
                depth -= 1;
            }
            cursor += 1;
        }
    }
    let delimiter = if field {
        cursor = record_body(tokens, cursor)?;
        Delimiter::Brace
    } else {
        Delimiter::Parenthesis
    };
    matches!(tokens.get(cursor), Some(TokenTree::Group(g)) if g.delimiter() == delimiter)
        .then_some(cursor)
}

// Only a group directly attached to a variant name holds its payload.
// Recurse normally into discriminants so local declarations are lowered.
fn scan(stream: TokenStream, variants: bool, source: &str, edits: &mut Changes) -> syn::Result<()> {
    let tokens: Vec<_> = stream.into_iter().collect();
    let mut index = 0;
    let mut start = variants;
    let mut payload = false;
    while index < tokens.len() {
        if variants {
            let item = &tokens[index];
            if start && (punct(Some(item), '#') ||
                matches!(item, TokenTree::Group(g) if g.delimiter() == Delimiter::Bracket))
            {
                index += 1;
                continue;
            }
            if let TokenTree::Group(group) = item {
                if payload {
                    if group.delimiter() == Delimiter::Brace {
                        parameters(group, true, source, edits)?;
                    }
                    payload = false;
                    index += 1;
                    continue;
                }
            }
            payload = start && matches!(item, TokenTree::Ident(_));
            start = punct(Some(item), ',');
        }
        let prev = index.checked_sub(1).and_then(|i| tokens.get(i));
        let before = index.checked_sub(2).and_then(|i| tokens.get(i));
        match &tokens[index] {
            TokenTree::Ident(name)
                if name == "fn" || name == "struct" || name == "enum" || name == "union" =>
            {
                let field = name != "fn";
                if let Some(offset) = header(&tokens[index..], field) {
                    index += offset;
                    if let TokenTree::Group(group) = &tokens[index] {
                        if name == "enum" {
                            scan(group.stream(), true, source, edits)?;
                        } else {
                            parameters(group, field, source, edits)?;
                        }
                    }
                }
            }
            TokenTree::Group(group) => {
                let attribute = punct(prev, '#') || (punct(before, '#') && punct(prev, '!'));
                let invocation = punct(prev, '!') && matches!(before, Some(TokenTree::Ident(_)));
                let definition = punct(before, '!') && matches!(prev, Some(TokenTree::Ident(_)));
                if !attribute && !invocation && !definition {
                    scan(group.stream(), false, source, edits)?;
                }
            }
            _ => {}
        }
        index += 1;
    }
    Ok(())
}

pub fn lower(
    source: &str,
    map: Option<&mut crate::project_syntax::EditMap>,
) -> Result<String, String> {
    let stream = source.parse::<TokenStream>().map_err(|e| e.to_string())?;
    let mut edits = Changes::default();
    scan(stream, false, source, &mut edits).map_err(syntax_error)?;
    edits.apply_mapped(source, map)
}

#[cfg(test)]
mod tests {
    use crate::project_syntax::{import, lower, lower_mapped, NativeMap};

    // Re-import field-bearing declarations with a where clause, a raw
    // label, tuple and unit variants, const expressions and attributes.
    #[test]
    fn native_variant_and_union_fields_round_trip() {
        let original = r#"enum Event<'a, T> where T: Fn(u64) -> String {
    Idle,
    Pair(u64, &'a str),
    #[doc = "input"] Data { #[doc = "payload"] labels: Vec<String>, callback: T, r#type: &'a str },
}
struct Frame<T> where T: Clone { rows: Vec<T> }
#[repr(C)] union Word { whole: u64, bytes: [u8; 8] }
enum Mask { First = { const fn tag(value: u64) -> u64 { value } tag(2) }, Second = 1 << 3 }
macro_rules! tokens { () => { enum Hidden { Row { x: u64 } } } }
fn label(x: Event<'_, F>) { if let Event::Data { labels, .. } = x { send(labels); } }
"#;
        let port = import(original).unwrap();
        assert!(port.contains("Pair(int, &'a str)"));
        assert!(port.contains("list<text> labels, T callback, &'a str r#type"));
        assert!(port.contains("where T: Clone { list<T> rows }"));
        assert!(port.contains("union Word { int whole, [u8; 8] bytes }"));
        assert!(port.contains("const fn tag(int value) -> int"));
        assert!(port.contains("enum Hidden { Row { x: u64 } }"));
        assert_eq!(lower(&port).unwrap(), original);
    }

    // Field moves retain byte locations even when an earlier type expands.
    #[test]
    fn native_variant_names_and_types_keep_source_offsets() {
        let source = "use rust native;\nenum Packet { Value { list<Unknown> /* λ */ items, id: int } }";
        let mut map = NativeMap::default();
        let output = lower_mapped(source, Some(&mut map)).unwrap();
        assert_eq!(output, "enum Packet { Value { items: /* λ */ Vec<Unknown>, id: u64 } }");
        for (generated, input) in [("items:", "items,"), ("λ", "λ"), ("Vec", "list"),
            ("Unknown", "Unknown"), ("u64", "int")] {
            assert_eq!(map.original(output.find(generated).unwrap()), source.find(input).unwrap());
        }
    }
}
