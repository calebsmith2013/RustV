// SPDX-License-Identifier: GPL-3.0-only
use super::*;

enum Element {
    Value(Ty),
    Borrowed(Ty),
}

impl Element {
    fn copied(self, at: impl Spanned) -> Result<Ty> {
        match self {
            Self::Borrowed(ty @ (Ty::Bool | Ty::Byte | Ty::Int | Ty::IntLiteral | Ty::Usize)) => {
                Ok(ty)
            }
            _ => fail(
                at,
                "copying a loop element requires a borrowed boolean or integer",
            ),
        }
    }
}

// Recover the element type while stripping iterator adapters that preserve
// visit order. References to bytes have the same RustV representation as u8.
fn source(b: &Body, expr: &Expr, indexed: bool) -> Result<(String, Element)> {
    if !indexed && matches!(expr, Expr::Range(_)) {
        return ranges::integer_loop(b, expr).map(|(code, ty)| (code, Element::Value(ty)));
    }
    if let Some(call) = method(expr, "chunks", 1)
        .or_else(|| method(expr, "chunks_exact", 1))
        .or_else(|| method(expr, "windows", 1))
    {
        let data = b.expected(&call.receiver, &Ty::Bytes)?;
        let width = b.expected(&call.args[0], &Ty::Usize)?;
        b.module("bytes");
        let code = format!("bytes.{}({}, {})", call.method, data.code, width.code);
        return Ok((code, Element::Value(Ty::Bytes)));
    }
    if let Some(call) = method(expr, "lines", 0)
        .or_else(|| method(expr, "split_whitespace", 0))
        .or_else(|| method(expr, "split", 1))
    {
        let input = b.expr(&call.receiver)?;
        if !input.ty.owned_string() {
            return fail(&call.receiver, "expected text for string iteration");
        }
        let ty = if input.ty == Ty::StaticText {
            Ty::StaticText
        } else {
            borrowed(b, &input, expr, Ty::Text)?
        };
        b.module("text");
        let code = if let Some(separator) = call.args.first() {
            let separator = strings::pattern(b, separator)?;
            format!("text.iter_split({}, {separator})", input.code)
        } else if call.method == "lines" {
            format!("text.iter_lines({})", input.code)
        } else {
            format!("text.iter_words({})", input.code)
        };
        return Ok((code, Element::Value(ty)));
    }
    let copied = method(expr, "copied", 0);
    let iter = copied.map_or(expr, |m| &*m.receiver);
    let borrowed = method(iter, "iter", 0);
    let adapter = borrowed.or_else(|| method(iter, "into_iter", 0));
    if (indexed || copied.is_some()) && adapter.is_none() {
        return fail(expr, "enumerate() and copied() require an iterator");
    }
    let base = adapter.map_or(iter, |m| &*m.receiver);
    // `&xs` borrows a vector for the duration of the loop. A byte-array
    // literal such as `&[0, 1]` is handled by the ordinary byte-slice parser.
    let borrowed_vector = match base {
        Expr::Reference(r) if r.attrs.is_empty() && r.mutability.is_none() => {
            b.expr(&r.expr).ok().filter(|v| matches!(v.ty, Ty::Vec(_)))
        }
        _ => None,
    };
    let by_ref = borrowed_vector.is_some() || borrowed.is_some();
    let value = match borrowed_vector {
        Some(v) => v,
        None => b.expr(base)?,
    };
    let item = match value.ty {
        Ty::Bytes => Element::Borrowed(Ty::Byte),
        Ty::Vec(elem) if by_ref => Element::Borrowed(*elem),
        Ty::Vec(elem) => Element::Value(*elem),
        _ => return fail(expr, "expected a vector, byte slice or supported iterator"),
    };
    let item = if copied.is_some() {
        Element::Value(item.copied(expr)?)
    } else {
        item
    };
    Ok((value.code, item))
}

fn binding(
    scope: &mut Body,
    pat: &Pat,
    item: Element,
    names: &mut BTreeSet<String>,
) -> Result<String> {
    if matches!(pat, Pat::Wild(w) if w.attrs.is_empty()) {
        return Ok(scope.fresh());
    }
    let (pat, ty) = match (pat, item) {
        (Pat::Reference(r), Element::Value(Ty::ByteRef))
            if r.attrs.is_empty() && r.mutability.is_none() =>
        {
            (&*r.pat, Ty::Byte)
        }
        (Pat::Reference(r), item) if r.attrs.is_empty() && r.mutability.is_none() => {
            (&*r.pat, item.copied(pat)?)
        }
        (_, Element::Value(ty)) => (pat, ty),
        (_, Element::Borrowed(Ty::Byte)) => (pat, Ty::ByteRef),
        (_, Element::Borrowed(Ty::Named(name))) => (pat, Ty::NamedRef(name)),
        _ => return fail(pat, "use &value or iter().copied() for a borrowed scalar"),
    };
    let id = control::simple_pat(pat)?;
    if id.mutability.is_some() {
        return fail(id, "expected an immutable loop binding");
    }
    if !names.insert(id.ident.to_string()) {
        return fail(id, "duplicate loop binding");
    }
    scope.bind(&id.ident, ty, false)
}

pub(super) fn for_loop(b: &Body, f: &syn::ExprForLoop, indent: &str) -> Result<String> {
    let enumerate = method(&f.expr, "enumerate", 0);
    let expr = enumerate.map_or(&*f.expr, |m| &*m.receiver);
    let indices = method(&f.expr, "char_indices", 0);
    let indexed = enumerate.is_some() || indices.is_some();
    let (sequence, ty) = if let Some(chars) = indices.or_else(|| method(expr, "chars", 0)) {
        let text = b.expr(&chars.receiver)?;
        if !text.ty.owned_string() {
            return fail(&chars.receiver, "expected text for character iteration");
        }
        (text.code, Element::Value(Ty::Char))
    } else {
        source(b, expr, indexed)?
    };
    let mut scope = b.clone();
    scope.in_loop = true;
    let mut names = BTreeSet::new();
    let mut prelude = String::new();
    let mut each = String::new();
    let bindings = if indexed {
        match &*f.pat {
            Pat::Tuple(pair) if pair.attrs.is_empty() && pair.elems.len() == 2 => {
                let index = binding(
                    &mut scope,
                    &pair.elems[0],
                    Element::Value(Ty::Usize),
                    &mut names,
                )?;
                let item = binding(&mut scope, &pair.elems[1], ty, &mut names)?;
                if enumerate.is_some() && method(expr, "chars", 0).is_some() {
                    // Rust enumerate counts scalars. The native text loop's pair
                    // binding supplies UTF-8 offsets, so keep a separate ordinal.
                    let counter = scope.fresh();
                    prelude = format!("{indent}let mut {counter} = 0;\n");
                    each = format!(
                        "{indent}    let {index} = {counter};\n{indent}    {counter} += 1;\n"
                    );
                    item
                } else {
                    format!("{index}, {item}")
                }
            }
            Pat::Wild(w) if w.attrs.is_empty() => scope.fresh(),
            _ => {
                return fail(
                    &f.pat,
                    "indexed iteration expects an (index, value) pattern or _",
                )
            }
        }
    } else {
        binding(&mut scope, &f.pat, ty, &mut names)?
    };
    let body = scope.block(&f.body, &format!("{indent}    "), None)?;
    Ok(format!(
        "{prelude}{indent}for {bindings} in {sequence} {{\n{each}{body}{indent}}}\n"
    ))
}
