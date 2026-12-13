// SPDX-License-Identifier: GPL-3.0-only
//! Type-first parameters and named record fields. Types use the native
//! profile's full grammar, including lifetimes, associated types and bounds.
use crate::project_syntax::{syntax_error, Changes};
use proc_macro2::{Delimiter, Group, Span, TokenStream, TokenTree};
use syn::{
    parse::{ParseStream, Parser},
    spanned::Spanned,
    visit::{self, Visit},
    Attribute, Field, Fields, FnArg, Ident, ItemStruct, Pat, Signature, Token, Type, Visibility,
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

    fn visit_item_struct(&mut self, record: &'ast ItemStruct) {
        if let Fields::Named(named) = &record.fields {
            if record.generics.where_clause.is_none() {
                for field in &named.named {
                    if let Some(name) = &field.ident {
                        self.typed(name.span(), &field.ty);
                    }
                }
            }
        }
        visit::visit_item_struct(self, record);
    }

    fn visit_attribute(&mut self, _: &'ast Attribute) {}
}

pub fn import(source: &str) -> Result<String, String> {
    let file = syn::parse_str::<syn::File>(source).map_err(syntax_error)?;
    let mut visitor = Declarations {
        source,
        edits: Changes::default(),
    };
    visitor.visit_file(&file);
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
        Delimiter::Brace
    } else {
        Delimiter::Parenthesis
    };
    matches!(tokens.get(cursor), Some(TokenTree::Group(g)) if g.delimiter() == delimiter)
        .then_some(cursor)
}

fn scan(stream: TokenStream, source: &str, edits: &mut Changes) -> syn::Result<()> {
    let tokens: Vec<_> = stream.into_iter().collect();
    let mut index = 0;
    while index < tokens.len() {
        let prev = index.checked_sub(1).and_then(|i| tokens.get(i));
        let before = index.checked_sub(2).and_then(|i| tokens.get(i));
        match &tokens[index] {
            TokenTree::Ident(name) if name == "fn" || name == "struct" => {
                let field = name == "struct";
                if let Some(offset) = header(&tokens[index..], field) {
                    index += offset;
                    if let TokenTree::Group(group) = &tokens[index] {
                        parameters(group, field, source, edits)?;
                    }
                }
            }
            TokenTree::Group(group) => {
                let attribute = punct(prev, '#') || (punct(before, '#') && punct(prev, '!'));
                let invocation = punct(prev, '!') && matches!(before, Some(TokenTree::Ident(_)));
                let definition = punct(before, '!') && matches!(prev, Some(TokenTree::Ident(_)));
                if !attribute && !invocation && !definition {
                    scan(group.stream(), source, edits)?;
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
    scan(stream, source, &mut edits).map_err(syntax_error)?;
    edits.apply_mapped(source, map)
}
