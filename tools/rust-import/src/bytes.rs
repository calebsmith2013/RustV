// SPDX-License-Identifier: GPL-3.0-only
use super::{fail, Body, Result, Ty, Value};
use std::fmt::Write;
use syn::{BinOp, Expr, ExprMethodCall, Lit, Pat, PathArguments, Stmt, Type, UnOp};

pub(super) fn rust_type(t: &Type) -> Option<Result<Ty>> {
    let is_u8 = |t: &Type| matches!(t, Type::Path(p) if p.qself.is_none() && p.path.is_ident("u8"));
    match t {
        t if is_u8(t) => Some(Ok(Ty::Byte)),
        Type::Path(p) if p.qself.is_none() && p.path.is_ident("usize") => Some(Ok(Ty::Usize)),
        Type::Reference(r) if r.mutability.is_none() && r.lifetime.is_none() => match &*r.elem {
            t if is_u8(t) => Some(Ok(Ty::ByteRef)),
            Type::Slice(s) if is_u8(&s.elem) => Some(Ok(Ty::Bytes)),
            _ => None,
        },
        _ => None,
    }
}

fn value(code: String, ty: Ty) -> Value {
    Value { code, ty }
}

fn byte_string(bytes: impl IntoIterator<Item = u8>) -> String {
    let bytes: Vec<_> = bytes.into_iter().collect();
    if bytes
        .iter()
        .all(|b| matches!(b, b' '..=b'~' | b'\n' | b'\r' | b'\t'))
    {
        let mut code = String::from("b\"");
        for byte in bytes {
            match byte {
                b'"' => code.push_str("\\\""),
                b'\\' => code.push_str("\\\\"),
                b'\n' => code.push_str("\\n"),
                b'\r' => code.push_str("\\r"),
                b'\t' => code.push_str("\\t"),
                _ => code.push(char::from(byte)),
            }
        }
        code.push('"');
        return code;
    }
    let mut code = String::from("hex\"");
    for byte in bytes {
        write!(code, "{byte:02x}").unwrap();
    }
    code.push('"');
    code
}

fn byte_number(expr: &Expr) -> Option<u8> {
    let Expr::Lit(l) = expr else { return None };
    if !l.attrs.is_empty() {
        return None;
    }
    match &l.lit {
        Lit::Int(i) if matches!(i.suffix(), "" | "u8") => i.base10_parse().ok(),
        Lit::Byte(b) if b.suffix().is_empty() => Some(b.value()),
        _ => None,
    }
}

fn is_ident(e: &Expr, name: &syn::Ident) -> bool {
    matches!(e, Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident(name))
}

fn path_is(e: &Expr, parts: &[&str]) -> bool {
    matches!(e, Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none()
        && p.path.segments.len() == parts.len()
        && p.path.segments.iter().zip(parts).all(|(s,n)| s.ident == *n && matches!(s.arguments, PathArguments::None)))
}

fn simple_closure<'a>(b: &Body, e: &'a Expr) -> Option<(&'a syn::Ident, &'a Expr)> {
    let Expr::Closure(c) = e else { return None };
    if !c.attrs.is_empty()
        || c.inputs.len() != 1
        || c.lifetimes.is_some()
        || c.constness.is_some()
        || c.asyncness.is_some()
        || c.movability.is_some()
        || !matches!(c.output, syn::ReturnType::Default)
    {
        return None;
    }
    let Pat::Ident(p) = &c.inputs[0] else {
        return None;
    };
    if !p.attrs.is_empty() || p.by_ref.is_some() || p.subpat.is_some() || p.mutability.is_some() {
        return None;
    }
    b.constants.binding(&p.ident).ok()?;
    Some((&p.ident, &c.body))
}

// A pure predicate over one u8 has only 256 possible inputs. Evaluate both
// syntax branches before combining them so unsupported operations never get
// silently folded away by a short circuit.
fn predicate(e: &Expr, parameter: &syn::Ident, byte: u8) -> Option<bool> {
    match e {
        Expr::Paren(p) if p.attrs.is_empty() => predicate(&p.expr, parameter, byte),
        Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => match b.block.stmts.as_slice()
        {
            [Stmt::Expr(tail, None)] => predicate(tail, parameter, byte),
            _ => None,
        },
        Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, UnOp::Not(_)) => {
            Some(!predicate(&u.expr, parameter, byte)?)
        }
        Expr::Binary(b) if b.attrs.is_empty() => {
            if matches!(b.op, BinOp::Or(_) | BinOp::And(_)) {
                let left = predicate(&b.left, parameter, byte)?;
                let right = predicate(&b.right, parameter, byte)?;
                return Some(if matches!(b.op, BinOp::Or(_)) {
                    left || right
                } else {
                    left && right
                });
            }
            let operand = |v: &Expr| match v {
                Expr::Unary(u)
                    if u.attrs.is_empty()
                        && matches!(u.op, UnOp::Deref(_))
                        && is_ident(&u.expr, parameter) =>
                {
                    Some(byte)
                }
                _ => byte_number(v),
            };
            let left = operand(&b.left)?;
            let right = operand(&b.right)?;
            match b.op {
                BinOp::Eq(_) => Some(left == right),
                BinOp::Ne(_) => Some(left != right),
                BinOp::Lt(_) => Some(left < right),
                BinOp::Le(_) => Some(left <= right),
                BinOp::Gt(_) => Some(left > right),
                BinOp::Ge(_) => Some(left >= right),
                _ => None,
            }
        }
        _ => None,
    }
}

fn range(b: &Body, data: &Value, r: &syn::ExprRange, checked: bool) -> Result<Value> {
    if !r.attrs.is_empty() {
        return fail(r, "unsupported attribute on byte range");
    }
    let first = match &r.start {
        Some(index) => b.expected(index, &Ty::Usize)?.code,
        None => "0".to_string(),
    };
    let end = match &r.end {
        Some(index) => format!("some({})", b.expected(index, &Ty::Usize)?.code),
        None => "none()".into(),
    };
    let closed = matches!(r.limits, syn::RangeLimits::Closed(_));
    let (name, ty) = if checked {
        ("get_range", Ty::Option(Box::new(Ty::Bytes)))
    } else {
        ("index_range", Ty::Bytes)
    };
    b.module("bytes");
    Ok(value(
        format!("bytes.{name}({}, {first}, {end}, {closed})", data.code),
        ty,
    ))
}

fn method(b: &Body, m: &ExprMethodCall) -> Option<Result<Value>> {
    if !m.attrs.is_empty() || m.turbofish.is_some() {
        return None;
    }
    let receiver = &*m.receiver;
    let name = m.method.to_string();
    if name == "len" && m.args.is_empty() {
        if let Expr::Lit(lit) = receiver {
            if let Lit::ByteStr(bytes) = &lit.lit {
                if lit.attrs.is_empty() && bytes.suffix().is_empty() {
                    return Some(Ok(value(bytes.value().len().to_string(), Ty::Usize)));
                }
            }
        }
    }
    if name == "checked_sub"
        && m.args.len() == 1
        && matches!(receiver, Expr::Path(_) | Expr::Lit(_))
        && matches!(&m.args[0], Expr::Path(_) | Expr::Lit(_))
    {
        // Only duplicate reads of local values or literals.
        let left = b.expr(receiver).ok()?;
        if matches!(left.ty, Ty::Int | Ty::Usize) {
            return Some(b.expected(&m.args[0], &left.ty).map(|right| {
                let a = left.code;
                let c = right.code;
                value(
                    format!("if {a} >= {c} {{ some({a} - {c}) }} else {{ none() }}"),
                    Ty::Option(Box::new(left.ty)),
                )
            }));
        }
    }
    if name == "is_ascii_whitespace" && m.args.is_empty() {
        let byte = b.expr(receiver).ok()?;
        if matches!(byte.ty, Ty::Byte | Ty::ByteRef) {
            b.module("bytes");
            let set = byte_string((u8::MIN..=u8::MAX).filter(u8::is_ascii_whitespace));
            return Some(Ok(value(
                format!("bytes.option_in_set(some({}), {set})", byte.code),
                Ty::Bool,
            )));
        }
    }
    if name == "is_ok" && m.args.is_empty() {
        let Expr::Call(c) = receiver else { return None };
        if c.attrs.is_empty()
            && c.args.len() == 1
            && (path_is(&c.func, &["std", "str", "from_utf8"])
                || path_is(&c.func, &["core", "str", "from_utf8"]))
        {
            b.module("bytes");
            return Some(
                b.expected(&c.args[0], &Ty::Bytes)
                    .map(|v| value(format!("bytes.valid_utf8({})", v.code), Ty::Bool)),
            );
        }
        return None;
    }
    if matches!(name.as_str(), "all" | "any") && m.args.len() == 1 {
        let Expr::MethodCall(iter) = receiver else {
            return None;
        };
        if !iter.attrs.is_empty() || iter.turbofish.is_some() {
            return None;
        }
        // Other iterator receivers may be handled by the text importer.
        if iter.method != "iter" && iter.method != "windows" {
            return None;
        }
        let source = b.expr(&iter.receiver).ok()?;
        if source.ty != Ty::Bytes {
            return None;
        }
        let (parameter, test) = simple_closure(b, &m.args[0])?;
        if iter.method == "windows" && iter.args.len() == 1 && name == "any" {
            let Expr::Binary(cmp) = test else { return None };
            if !cmp.attrs.is_empty()
                || !matches!(cmp.op, BinOp::Eq(_))
                || !is_ident(&cmp.left, parameter)
            {
                return None;
            }
            // Moving the needle out of the closure preserves evaluation order
            // for an immutable byte string literal, including an empty slice.
            let Expr::Lit(l) = &*cmp.right else {
                return None;
            };
            let Lit::ByteStr(needle) = &l.lit else {
                return None;
            };
            if !l.attrs.is_empty() || !needle.suffix().is_empty() {
                return None;
            }
            b.module("bytes");
            return Some(b.expected(&iter.args[0], &Ty::Usize).map(|width| {
                value(
                    format!(
                        "bytes.contains_window({}, {}, {})",
                        source.code,
                        width.code,
                        byte_string(needle.value())
                    ),
                    Ty::Bool,
                )
            }));
        }
        if iter.method == "iter" && iter.args.is_empty() {
            let mut set = Vec::new();
            for byte in u8::MIN..=u8::MAX {
                if predicate(test, parameter, byte)? {
                    set.push(byte);
                }
            }
            b.module("bytes");
            let op = if name == "any" {
                "contains_any"
            } else {
                "all_in_set"
            };
            return Some(Ok(value(
                format!("bytes.{op}({}, {})", source.code, byte_string(set)),
                Ty::Bool,
            )));
        }
        return None;
    }
    if name == "is_some_and" && m.args.len() == 1 {
        if let Some((parameter, Expr::Binary(cmp))) = simple_closure(b, &m.args[0]) {
            if cmp.attrs.is_empty()
                && matches!(cmp.op, BinOp::Eq(_))
                && is_ident(&cmp.left, parameter)
            {
                if let Expr::Array(array) = &*cmp.right {
                    if !array.attrs.is_empty() {
                        return None;
                    }
                    let bytes = array
                        .elems
                        .iter()
                        .map(byte_number)
                        .collect::<Option<Vec<_>>>()?;
                    let v = b.expr(receiver).ok()?;
                    if v.ty == Ty::Option(Box::new(Ty::Bytes)) {
                        return Some(Ok(value(
                            format!("({} == some({}))", v.code, byte_string(bytes)),
                            Ty::Bool,
                        )));
                    }
                }
            }
        }
    }
    if name == "is_some_and"
        && m.args.len() == 1
        && path_is(&m.args[0], &["u8", "is_ascii_whitespace"])
    {
        let opt = b.expr(receiver).ok()?;
        if opt.ty != Ty::Option(Box::new(Ty::ByteRef)) {
            return None;
        }
        b.module("bytes");
        let whitespace = byte_string((u8::MIN..=u8::MAX).filter(u8::is_ascii_whitespace));
        return Some(Ok(value(
            format!("bytes.option_in_set({}, {whitespace})", opt.code),
            Ty::Bool,
        )));
    }
    if !matches!(
        name.as_str(),
        "get" | "len" | "is_empty" | "starts_with" | "ends_with" | "as_bytes"
    ) {
        return None;
    }
    let v = b.expr(receiver).ok()?;
    if name == "as_bytes"
        && m.args.is_empty()
        && matches!(v.ty, Ty::StaticText | Ty::Text | Ty::String)
    {
        b.module("encoding");
        return Some(Ok(value(format!("encoding.bytes({})", v.code), Ty::Bytes)));
    }
    if v.ty != Ty::Bytes {
        return None;
    }
    b.module("bytes");
    if name == "get" && m.args.len() == 1 {
        if let Expr::Range(r) = &m.args[0] {
            return Some(range(b, &v, r, true));
        }
    }
    let code = v.code;
    Some(match (name.as_str(), m.args.len()) {
        ("get", 1) => b.expected(&m.args[0], &Ty::Usize).map(|i| {
            value(
                format!("bytes.get({code}, {})", i.code),
                Ty::Option(Box::new(Ty::ByteRef)),
            )
        }),
        ("len", 0) => Ok(value(format!("bytes.len({code})"), Ty::Usize)),
        ("is_empty", 0) => Ok(value(format!("(bytes.len({code}) == 0)"), Ty::Bool)),
        ("starts_with" | "ends_with", 1) => b
            .expected(&m.args[0], &Ty::Bytes)
            .map(|p| value(format!("bytes.{name}({code}, {})", p.code), Ty::Bool)),
        _ => fail(m, "unsupported byte slice method or arguments"),
    })
}

pub(super) fn expr(b: &Body, e: &Expr) -> Option<Result<Value>> {
    match e {
        Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
            Lit::Byte(v) if v.suffix().is_empty() => {
                Some(Ok(value(v.value().to_string(), Ty::Byte)))
            }
            Lit::ByteStr(v) if v.suffix().is_empty() => {
                Some(Ok(value(byte_string(v.value()), Ty::Bytes)))
            }
            Lit::Int(v) if v.suffix() == "u8" => Some(
                v.base10_parse::<u8>()
                    .map(|n| value(n.to_string(), Ty::Byte)),
            ),
            Lit::Int(v) if v.suffix() == "usize" => Some(
                v.base10_parse::<usize>()
                    .map(|n| value(n.to_string(), Ty::Usize)),
            ),
            _ => None,
        },
        Expr::Path(_) if path_is(e, &["usize", "MAX"]) => {
            Some(Ok(value(usize::MAX.to_string(), Ty::Usize)))
        }
        Expr::Reference(r) if r.attrs.is_empty() && r.mutability.is_none() => {
            if let Expr::Index(i) = &*r.expr {
                if i.attrs.is_empty() {
                    if let Expr::Range(bounds) = &*i.index {
                        let data = b.expr(&i.expr).ok()?;
                        if data.ty == Ty::Bytes {
                            return Some(range(b, &data, bounds, false));
                        }
                    }
                }
            }
            if let Expr::Array(a) = &*r.expr {
                if !a.attrs.is_empty() {
                    return None;
                }
                let values = a
                    .elems
                    .iter()
                    .map(byte_number)
                    .collect::<Option<Vec<_>>>()?;
                return Some(Ok(value(byte_string(values), Ty::Bytes)));
            }
            let v = b.expr(&r.expr).ok()?;
            (v.ty == Ty::Byte).then_some(Ok(value(v.code, Ty::ByteRef)))
        }
        Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, UnOp::Deref(_)) => {
            let v = b.expr(&u.expr).ok()?;
            (v.ty == Ty::ByteRef).then_some(Ok(value(v.code, Ty::Byte)))
        }
        Expr::Index(i) if i.attrs.is_empty() => {
            let v = b.expr(&i.expr).ok()?;
            if v.ty != Ty::Bytes {
                return None;
            }
            b.module("bytes");
            Some(
                b.expected(&i.index, &Ty::Usize)
                    .map(|n| value(format!("bytes.index({}, {})", v.code, n.code), Ty::Byte)),
            )
        }
        Expr::Macro(m) if m.attrs.is_empty() && m.mac.path.is_ident("matches") => {
            use syn::parse::Parser;
            let parse = |stream: syn::parse::ParseStream| -> syn::Result<_> {
                let expr: Expr = stream.parse()?;
                stream.parse::<syn::Token![,]>()?;
                let pattern = Pat::parse_multi_with_leading_vert(stream)?;
                stream.parse::<Option<syn::Token![,]>>()?;
                Ok((expr, pattern))
            };
            let (input, pat) = parse.parse2(m.mac.tokens.clone()).ok()?;
            let byte = b.expr(&input).ok()?;
            if !matches!(byte.ty, Ty::Byte | Ty::ByteRef) {
                return None;
            }
            let choices = match &pat {
                Pat::Or(o) if o.attrs.is_empty() => o.cases.iter().collect(),
                p => vec![p],
            };
            let mut members = Vec::new();
            for choice in choices {
                let Pat::Lit(lit) = choice else { return None };
                members.push(byte_number(&Expr::Lit(lit.clone()))?);
            }
            b.module("bytes");
            Some(Ok(value(
                format!(
                    "bytes.option_in_set(some({}), {})",
                    byte.code,
                    byte_string(members)
                ),
                Ty::Bool,
            )))
        }
        Expr::MethodCall(m) => method(b, m),
        _ => None,
    }
}
