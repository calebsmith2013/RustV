// SPDX-License-Identifier: GPL-3.0-only
use super::*;

pub(super) fn pattern(b: &Body, expr: &Expr) -> Result<String> {
    let v = b.expr(expr)?;
    if matches!(v.ty, Ty::Text | Ty::StaticText | Ty::Char) {
        Ok(v.code)
    } else {
        fail(expr, "expected a string or character separator")
    }
}

// Rust coerces &String to &str when appending to a String.
pub(super) fn suffix(b: &Body, arg: &Expr) -> Result<String> {
    if let Expr::Reference(r) = arg {
        if r.attrs.is_empty() && r.mutability.is_none() {
            let value = b.expr(&r.expr)?;
            if value.ty.owned_string() {
                return Ok(value.code);
            }
        }
        return fail(arg, "expected a borrowed string");
    }
    Ok(b.expected(arg, &Ty::Text)?.code)
}

pub(super) fn expr(b: &Body, e: &Expr) -> Option<Result<Value>> {
    if let Expr::Call(c) = e {
        if let Expr::Path(p) = &*c.func {
            if c.attrs.is_empty()
                && p.attrs.is_empty()
                && p.qself.is_none()
                && c.args.is_empty()
                && matches!(
                    path_name(&p.path).as_str(),
                    "String::new" | "std::string::String::new"
                )
            {
                return Some(Ok(Value {
                    code: "\"\"".into(),
                    ty: Ty::String,
                }));
            }
        }
    }
    let Expr::MethodCall(m) = e else { return None };
    if !m.attrs.is_empty() || m.turbofish.is_some() {
        return None;
    }
    let op = m.method.to_string();
    if op == "count" && m.args.is_empty() {
        let chars = method(&m.receiver, "chars", 0)?;
        return Some((|| {
            let value = b.expr(&chars.receiver)?;
            if !value.ty.owned_string() {
                return fail(chars, "expected a string");
            }
            Ok(sdk(b, "text", "char_count", &[&value.code], Ty::Usize))
        })());
    }
    if !matches!(
        op.as_str(),
        "len"
            | "as_str"
            | "to_owned"
            | "to_string"
            | "is_empty"
            | "to_ascii_lowercase"
            | "rsplit_once"
            | "strip_prefix"
            | "strip_suffix"
            | "starts_with"
            | "ends_with"
            | "contains"
            | "find"
            | "rfind"
            | "get"
            | "repeat"
            | "push_str"
            | "push"
            | "clear"
    ) {
        return None;
    }
    let v = b.expr(&m.receiver).ok()?;
    if v.ty == Ty::Char && op == "to_string" && m.args.is_empty() {
        return Some(Ok(Value {
            code: v.code,
            ty: Ty::String,
        }));
    }
    if !v.ty.owned_string() {
        return None;
    }
    let n = m.args.len();
    Some((|| {
        Ok(match (op.as_str(), n) {
            ("find" | "rfind", 1) => {
                let needle = pattern(b, &m.args[0])?;
                sdk(
                    b,
                    "text",
                    &op,
                    &[&v.code, &needle],
                    Ty::Option(Box::new(Ty::Usize)),
                )
            }
            ("get", 1) => {
                let Expr::Range(range) = &m.args[0] else {
                    return fail(m, "text get expects a byte range");
                };
                return ranges::slice_value(b, &v, range, true);
            }
            ("repeat", 1) => {
                let count = b.expected(&m.args[0], &Ty::Usize)?;
                sdk(b, "text", "repeat", &[&v.code, &count.code], Ty::String)
            }
            ("push_str" | "push", 1) | ("clear", 0) => {
                let Expr::Path(p) = &*m.receiver else {
                    return fail(m, "string updates require a mutable local");
                };
                let local = p
                    .path
                    .get_ident()
                    .and_then(|id| b.vars.get(&id.to_string()));
                if v.ty != Ty::String || !local.is_some_and(|var| var.mutable) {
                    return fail(m, "string updates require a mutable String local");
                }
                let code = match op.as_str() {
                    "clear" => format!("text_clear({})", v.code),
                    "push_str" => format!("text_append({}, {})", v.code, suffix(b, &m.args[0])?),
                    _ => format!(
                        "text_append({}, {})",
                        v.code,
                        b.expected(&m.args[0], &Ty::Char)?.code
                    ),
                };
                Value { code, ty: Ty::Unit }
            }
            ("as_str", 0) if v.ty == Ty::String => Value {
                ty: borrowed(b, &v, e, Ty::Text)?,
                code: v.code,
            },
            ("to_owned" | "to_string", 0) => Value {
                code: v.code,
                ty: Ty::String,
            },
            ("is_empty", 0) => Value {
                code: format!("({} == \"\")", v.code),
                ty: Ty::Bool,
            },
            ("len", 0) => sdk(b, "text", "byte_len", &[&v.code], Ty::Usize),
            ("to_ascii_lowercase", 0) => sdk(b, "text", "ascii_lower", &[&v.code], Ty::String),
            ("rsplit_once", 1) => {
                borrowed(b, &v, e, Ty::Text)?;
                sdk(
                    b,
                    "text",
                    "rsplit_once",
                    &[&v.code, &pattern(b, &m.args[0])?],
                    Ty::Option(Box::new(Ty::TextPair)),
                )
            }
            ("strip_prefix" | "strip_suffix", 1) => {
                let result = Ty::Option(Box::new(borrowed(b, &v, e, Ty::Text)?));
                sdk(b, "text", &op, &[&v.code, &pattern(b, &m.args[0])?], result)
            }
            ("starts_with" | "ends_with", 1) => sdk(
                b,
                "text",
                &op,
                &[&v.code, &pattern(b, &m.args[0])?],
                Ty::Bool,
            ),
            ("contains", 1) => {
                if let Expr::Array(a) = &m.args[0] {
                    let mut points = Vec::new();
                    for el in &a.elems {
                        let Expr::Lit(l) = el else {
                            return fail(el, "expected a character literal");
                        };
                        let Lit::Char(c) = &l.lit else {
                            return fail(el, "expected a character literal");
                        };
                        if !l.attrs.is_empty() || !c.suffix().is_empty() {
                            return fail(el, "unsupported character literal");
                        }
                        points.push((c.value() as u32).to_string());
                    }
                    sdk(
                        b,
                        "text",
                        "contains_any",
                        &[&v.code, &format!("[{}]", points.join(", "))],
                        Ty::Bool,
                    )
                } else {
                    Value {
                        code: format!("text_contains({}, {})", v.code, pattern(b, &m.args[0])?),
                        ty: Ty::Bool,
                    }
                }
            }
            _ => return fail(m, "unsupported string method"),
        })
    })())
}
