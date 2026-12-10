// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use syn::{ExprMethodCall, ItemUse, UseTree};

fn path_name(p: &syn::Path) -> String {
    if p.segments.iter().any(|s| !s.arguments.is_empty()) {
        return String::new();
    }
    p.segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

pub(super) fn supported_use(item: &ItemUse) -> bool {
    fn supported(tree: &UseTree, prefix: &str) -> bool {
        match tree {
            UseTree::Path(p) => supported(&p.tree, &format!("{prefix}{}::", p.ident)),
            UseTree::Group(g) => g.items.iter().all(|item| supported(item, prefix)),
            UseTree::Name(n) => matches!(
                format!("{prefix}{}", n.ident).as_str(),
                "std::path::Path" | "std::path::PathBuf" | "std::ffi::OsStr" | "std::ffi::OsString"
            ),
            _ => false,
        }
    }
    item.attrs.is_empty() && supported(&item.tree, "")
}

pub(super) fn rust_type(t: &Type) -> Option<Result<Ty>> {
    let (typ, borrowed) = match t {
        Type::Reference(r) if r.mutability.is_none() && r.lifetime.is_none() => (&*r.elem, true),
        t => (t, false),
    };
    let Type::Path(p) = typ else { return None };
    if p.qself.is_some() {
        return None;
    }
    Some(Ok(match (borrowed, path_name(&p.path).as_str()) {
        (true, "Path" | "std::path::Path") => Ty::Path,
        (false, "PathBuf" | "std::path::PathBuf") => Ty::PathBuf,
        (true, "OsStr" | "std::ffi::OsStr") => Ty::OsStr,
        (false, "OsString" | "std::ffi::OsString") => Ty::OsString,
        _ => return None,
    }))
}

fn text(ty: &Ty) -> bool {
    matches!(ty, Ty::String | Ty::Text | Ty::StaticText)
}
fn native_path(ty: &Ty) -> bool {
    matches!(ty, Ty::Path | Ty::PathBuf)
}
fn os_name(ty: &Ty) -> bool {
    matches!(ty, Ty::OsStr | Ty::OsString)
}
fn option(ty: Ty) -> Ty {
    Ty::Option(Box::new(ty))
}

fn sdk(b: &Body, module: &str, function: &str, args: &[&str], ty: Ty) -> Value {
    b.module(module);
    Value {
        code: format!("{module}.{function}({})", args.join(", ")),
        ty,
    }
}

fn path_arg(value: Value, at: &Expr) -> Result<String> {
    if text(&value.ty) {
        return Ok(format!("path({})", value.code));
    }
    if native_path(&value.ty) || os_name(&value.ty) {
        return Ok(value.code);
    }
    fail(at, "expected a native path or text")
}

// A borrowed result from an owned temporary would dangle in the Rust source.
// Reject that form even though RustV would keep the copied storage alive.
fn borrowed(b: &Body, receiver: &Value, at: &Expr, result: Ty) -> Result<Ty> {
    if b.signature.result.has_borrowed_result()
        && matches!(receiver.ty, Ty::String | Ty::PathBuf | Ty::OsString)
    {
        return fail(
            at,
            "borrow from owned storage in a function returning a reference",
        );
    }
    Ok(result)
}

fn method<'a>(e: &'a Expr, name: &str, args: usize) -> Option<&'a ExprMethodCall> {
    match e {
        Expr::MethodCall(m)
            if m.method == name
                && m.args.len() == args
                && m.attrs.is_empty()
                && m.turbofish.is_none() =>
        {
            Some(m)
        }
        _ => None,
    }
}

fn pattern(b: &Body, expr: &Expr) -> Result<String> {
    if let Expr::Lit(l) = expr {
        if let Lit::Char(c) = &l.lit {
            if !l.attrs.is_empty() || !c.suffix().is_empty() {
                return fail(c, "unsupported character literal");
            }
            return string(&syn::LitStr::new(&c.value().to_string(), c.span()));
        }
    }
    let v = b.expr(expr)?;
    if matches!(v.ty, Ty::Text | Ty::StaticText) {
        Ok(v.code)
    } else {
        fail(expr, "expected a string or character separator")
    }
}

fn formatted(b: &Body, m: &syn::ExprMacro) -> Result<Value> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(m.mac.tokens.clone())?;
    let mut it = args.iter();
    let Some(Expr::Lit(first)) = it.next() else {
        return fail(m, "expected literal format string");
    };
    let Lit::Str(fmt) = &first.lit else {
        return fail(first, "expected literal format string");
    };
    if !first.attrs.is_empty() || !fmt.suffix().is_empty() {
        return fail(m, "unsupported format literal");
    }
    let value = fmt.value();
    let mut parts = Vec::new();
    for (i, s) in value.split("{}").enumerate() {
        if s.contains(['{', '}']) {
            return fail(m, "expected positional {} placeholders");
        }
        if i > 0 {
            let arg = it
                .next()
                .ok_or_else(|| Error::new(m.span(), "missing format argument"))?;
            if matches!(arg, Expr::Call(c) if c.attrs.is_empty() && c.args.is_empty() && matches!(&*c.func, Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() && path_name(&p.path)=="std::process::id"))
            {
                b.module("env");
                parts.push("int_text(env.process_id())".into());
            } else {
                let v = b.expr(arg)?;
                parts.push(match v.ty {
                    Ty::String | Ty::StaticText | Ty::Text | Ty::DisplayPath => v.code,
                    Ty::Int | Ty::Byte | Ty::Usize | Ty::IntLiteral => {
                        format!("int_text({})", v.code)
                    }
                    _ => return fail(arg, "unsupported formatting type"),
                });
            }
        }
        if !s.is_empty() || value.is_empty() {
            parts.push(string(&syn::LitStr::new(s, fmt.span()))?);
        }
    }
    if it.next().is_some() {
        return fail(m, "unused format argument");
    }
    Ok(Value {
        code: format!("text_join([{}], \"\")", parts.join(", ")),
        ty: Ty::String,
    })
}

pub(super) fn expr(b: &Body, e: &Expr) -> Option<Result<Value>> {
    if let Expr::Macro(m) = e {
        if m.attrs.is_empty() && m.mac.path.is_ident("format") {
            return Some(formatted(b, m));
        }
    }
    if let Expr::Call(c) = e {
        if let Expr::Path(p) = &*c.func {
            let kind = match path_name(&p.path).as_str() {
                "Path::new" | "std::path::Path::new" => Some(Ty::Path),
                "PathBuf::from" | "std::path::PathBuf::from" => Some(Ty::PathBuf),
                "OsStr::new" | "std::ffi::OsStr::new" => Some(Ty::OsStr),
                "OsString::from" | "std::ffi::OsString::from" => Some(Ty::OsString),
                _ => None,
            };
            if let Some(ty) = kind {
                if !c.attrs.is_empty()
                    || !p.attrs.is_empty()
                    || p.qself.is_some()
                    || c.args.len() != 1
                {
                    return Some(fail(c, "expected one path argument"));
                }
                return Some((|| {
                    let arg = b.expr(&c.args[0])?;
                    // Path::new and OsStr::new expect a borrowed argument.
                    if matches!(ty, Ty::Path | Ty::OsStr)
                        && !matches!(arg.ty, Ty::Text | Ty::StaticText | Ty::OsStr | Ty::Path)
                    {
                        return fail(&c.args[0], "expected a borrowed path or string");
                    }
                    Ok(Value {
                        code: path_arg(arg, &c.args[0])?,
                        ty,
                    })
                })());
            }
        }
    }
    if let Expr::Field(f) = e {
        if let syn::Member::Unnamed(index) = &f.member {
            if f.attrs.is_empty() && index.index <= 1 {
                return match b.expr(&f.base) {
                    Ok(v) if v.ty == Ty::TextPair => Some(Ok(Value {
                        code: format!(
                            "{}.{}",
                            v.code,
                            if index.index == 0 { "first" } else { "second" }
                        ),
                        ty: Ty::Text,
                    })),
                    _ => None,
                };
            }
        }
    }
    let Expr::MethodCall(m) = e else { return None };
    if !m.attrs.is_empty() || m.turbofish.is_some() {
        return None;
    }
    let op = m.method.to_string();
    // Preserve the eager fallback semantics of unwrap_or: only elide a fallback
    // that reads an already-bound variable. rsplit always yields one segment.
    if op == "unwrap_or" && m.args.len() == 1 {
        if let Some(split) =
            method(&m.receiver, "next", 0).and_then(|n| method(&n.receiver, "rsplit", 1))
        {
            return Some((|| {
                if !matches!(&m.args[0], Expr::Path(_)) {
                    return fail(&m.args[0], "rsplit fallback must be a variable");
                }
                let input = b.expr(&split.receiver)?;
                if !text(&input.ty) {
                    return fail(&split.receiver, "expected a string");
                }
                let fallback = b.expr(&m.args[0])?;
                if !matches!(fallback.ty, Ty::Text | Ty::StaticText) {
                    return fail(&m.args[0], "expected &str");
                }
                Ok(sdk(
                    b,
                    "text",
                    "last_segment",
                    &[&input.code, &pattern(b, &split.args[0])?],
                    borrowed(b, &input, e, Ty::Text)?,
                ))
            })());
        }
    }
    if op == "all" && m.args.len() == 1 {
        if let Some(sequence) = method(&m.receiver, "bytes", 0) {
            return Some((|| {
                let input = b.expr(&sequence.receiver)?;
                if !text(&input.ty) {
                    return fail(sequence, "expected text");
                }
                let Expr::Closure(c) = &m.args[0] else {
                    return fail(m, "expected an ASCII byte predicate");
                };
                let Some(Pat::Ident(p)) = c.inputs.first() else {
                    return fail(c, "expected a byte parameter");
                };
                b.constants.binding(&p.ident)?;
                let Expr::MethodCall(pred) = &*c.body else {
                    return fail(c, "expected an ASCII digit predicate");
                };
                if c.inputs.len() != 1
                    || !c.attrs.is_empty()
                    || c.asyncness.is_some()
                    || c.constness.is_some()
                    || !matches!(c.output, ReturnType::Default)
                    || p.by_ref.is_some()
                    || p.subpat.is_some()
                    || !matches!(&*pred.receiver,Expr::Path(v) if v.attrs.is_empty() && v.path.is_ident(&p.ident))
                    || !pred.args.is_empty()
                    || !pred.attrs.is_empty()
                    || pred.turbofish.is_some()
                {
                    return fail(c, "unsupported ASCII byte predicate");
                }
                let func = match pred.method.to_string().as_str() {
                    "is_ascii_digit" => "ascii_digits",
                    "is_ascii_hexdigit" => "ascii_hex",
                    _ => return fail(pred, "unsupported ASCII byte predicate"),
                };
                Ok(sdk(b, "text", func, &[&input.code], Ty::Bool))
            })());
        }
    }
    if !matches!(
        op.as_str(),
        "display"
            | "to_str"
            | "to_path_buf"
            | "as_path"
            | "as_os_str"
            | "to_os_string"
            | "as_str"
            | "parent"
            | "file_name"
            | "file_stem"
            | "extension"
            | "with_file_name"
            | "join"
            | "is_empty"
            | "len"
            | "to_ascii_lowercase"
            | "starts_with"
            | "ends_with"
            | "strip_prefix"
            | "strip_suffix"
            | "is_some_and"
            | "rsplit_once"
            | "contains"
            | "to_owned"
            | "to_string"
            | "unwrap_or_default"
            | "ok_or_else"
    ) {
        return None;
    }
    // Leave methods on other types to the other expression handlers.
    let v = match b.expr(&m.receiver) {
        Ok(v) => v,
        Err(_) => return None,
    };
    let n = m.args.len();
    if op == "unwrap_or_default" && n == 0 && v.ty == option(Ty::OsStr) {
        return Some(Ok(Value {
            code: format!("option_unwrap_or({}, path(\"\"))", v.code),
            ty: Ty::OsStr,
        }));
    }
    if op == "is_some_and" && n == 1 && v.ty == option(Ty::TextPair) {
        return Some((|| {
            let Expr::Closure(c) = &m.args[0] else {
                return fail(m, "expected a pair predicate");
            };
            let Some(Pat::Tuple(pair)) = c.inputs.first() else {
                return fail(c, "expected a pair of names");
            };
            if c.inputs.len() != 1
                || pair.elems.len() != 2
                || !pair.attrs.is_empty()
                || c.asyncness.is_some()
                || c.constness.is_some()
                || !matches!(c.output, ReturnType::Default)
                || !c.attrs.is_empty()
            {
                return fail(c, "unsupported pair predicate");
            }
            let bound = b.fresh();
            let mut scope = b.clone();
            let mut seen = BTreeSet::new();
            for (pat, field) in pair.elems.iter().zip(["first", "second"]) {
                match pat {
                    Pat::Wild(w) if w.attrs.is_empty() => (),
                    Pat::Ident(p)
                        if p.attrs.is_empty()
                            && p.by_ref.is_none()
                            && p.mutability.is_none()
                            && p.subpat.is_none() =>
                    {
                        let n = b.constants.binding(&p.ident)?;
                        if !seen.insert(n.clone()) {
                            return fail(p, "duplicate pair binding");
                        }
                        scope.vars.insert(
                            n,
                            Local {
                                ty: Ty::Text,
                                code: format!("{bound}.{field}"),
                                mutable: false,
                            },
                        );
                    }
                    _ => return fail(pat, "unsupported tuple binding"),
                }
            }
            // A predicate closure has its own return type and propagation scope.
            let local_signature = Signature {
                params: Vec::new(),
                mutable: BTreeSet::new(),
                result: Ty::Bool,
            };
            scope.signature = &local_signature;
            let body = scope.expected(&c.body, &Ty::Bool)?;
            Ok(Value {
                code: format!(
                    "(if let some({bound}) = {} {{ {} }} else {{ false }})",
                    v.code, body.code
                ),
                ty: Ty::Bool,
            })
        })());
    }
    if op == "ok_or_else" && n == 1 {
        let Ty::Option(inner) = v.ty else { return None };
        return Some((|| {
            let Expr::Closure(c) = &m.args[0] else {
                return fail(m, "expected a zero-argument error closure");
            };
            if !c.inputs.is_empty()
                || c.asyncness.is_some()
                || c.constness.is_some()
                || !matches!(c.output, ReturnType::Default)
                || !c.attrs.is_empty()
            {
                return fail(c, "unsupported error closure");
            }
            // The error closure gets its own propagation scope in Rust. Until
            // the importer emits a separate closure, accept plain expressions
            // here and diagnose any attempt to propagate out of this scope.
            let closure_signature = Signature {
                params: Vec::new(),
                mutable: BTreeSet::new(),
                result: Ty::Unknown,
            };
            let mut scope = b.clone();
            scope.signature = &closure_signature;
            let error = scope.expr(&c.body)?;
            let bound = b.fresh();
            Ok(Value {
                code: format!(
                    "(if let some({bound}) = {} {{ ok({bound}) }} else {{ err({}) }})",
                    v.code, error.code
                ),
                ty: Ty::Result(inner, Box::new(error.ty)),
            })
        })());
    }
    if native_path(&v.ty) || os_name(&v.ty) {
        return Some((|| {
            let args = [v.code.as_str()];
            let path = native_path(&v.ty);
            let (func, ty) = match (op.as_str(), n) {
                ("to_path_buf", 0) if path => {
                    return Ok(Value {
                        code: v.code,
                        ty: Ty::PathBuf,
                    })
                }
                ("to_os_string", 0) if os_name(&v.ty) => {
                    return Ok(Value {
                        code: v.code,
                        ty: Ty::OsString,
                    })
                }
                ("as_path", 0) if v.ty == Ty::PathBuf => {
                    return Ok(Value {
                        ty: borrowed(b, &v, e, Ty::Path)?,
                        code: v.code,
                    })
                }
                ("as_os_str", 0) if path || v.ty == Ty::OsString => {
                    return Ok(Value {
                        ty: borrowed(b, &v, e, Ty::OsStr)?,
                        code: v.code,
                    })
                }
                ("file_name", 0) | ("file_stem", 0) | ("extension", 0) if path => {
                    (op.as_str(), option(borrowed(b, &v, e, Ty::OsStr)?))
                }
                ("parent", 0) if path => ("parent", option(borrowed(b, &v, e, Ty::Path)?)),
                ("to_str", 0) => ("to_text", option(borrowed(b, &v, e, Ty::Text)?)),
                ("display", 0) if path => ("display", Ty::DisplayPath),
                ("is_empty", 0) if os_name(&v.ty) => ("empty", Ty::Bool),
                ("join" | "with_file_name", 1) if path => {
                    let arg = path_arg(b.expr(&m.args[0])?, &m.args[0])?;
                    return Ok(sdk(
                        b,
                        "fs",
                        if op == "join" {
                            "join_path"
                        } else {
                            "with_file_name"
                        },
                        &[&v.code, &arg],
                        Ty::PathBuf,
                    ));
                }
                _ => return fail(m, "unsupported native path method"),
            };
            Ok(sdk(b, "fs", func, &args, ty))
        })());
    }
    if op == "to_string" && n == 0 && v.ty == Ty::DisplayPath {
        return Some(Ok(Value {
            code: v.code,
            ty: Ty::String,
        }));
    }
    if !text(&v.ty) {
        return None;
    }
    Some((|| {
        Ok(match (op.as_str(), n) {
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
                    option(Ty::TextPair),
                )
            }
            ("strip_prefix" | "strip_suffix", 1) => {
                let result = option(borrowed(b, &v, e, Ty::Text)?);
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

/// An unsuffixed parse needs its enclosing type. In particular, failure and
/// overflow return None, while the closure runs only for a true condition.
pub(super) fn expected(b: &Body, e: &Expr, ty: &Ty) -> Option<Result<Value>> {
    if *ty != option(Ty::Int) {
        return None;
    }
    let flat = method(e, "flatten", 0)?;
    let then = method(&flat.receiver, "then", 1)?;
    let Expr::Closure(c) = &then.args[0] else {
        return None;
    };
    let ok = method(&c.body, "ok", 0)?;
    let parse = method(&ok.receiver, "parse", 0)?;
    Some((|| {
        if !c.inputs.is_empty()
            || c.asyncness.is_some()
            || c.constness.is_some()
            || !matches!(c.output, ReturnType::Default)
            || !c.attrs.is_empty()
        {
            return fail(c, "unsupported parsing closure");
        }
        let test = b.expected(&then.receiver, &Ty::Bool)?;
        let input = b.expr(&parse.receiver)?;
        if !text(&input.ty) {
            return fail(parse, "expected text");
        }
        let parsed = sdk(b, "text", "parse_u64", &[&input.code], ty.clone());
        Ok(Value {
            code: format!("(if {} {{ {} }} else {{ none() }})", test.code, parsed.code),
            ty: ty.clone(),
        })
    })())
}

pub(super) fn statement(b: &Body, e: &Expr, indent: &str) -> Option<Result<String>> {
    let m = method(e, "push", 1)?;
    let Expr::Path(p) = &*m.receiver else {
        return None;
    };
    let id = p.path.get_ident()?;
    let local = b.vars.get(&id.to_string())?;
    if local.ty != Ty::OsString {
        return None;
    }
    Some((|| {
        if !p.attrs.is_empty() || p.qself.is_some() || !local.mutable {
            return fail(p, "OsString::push needs a mutable local");
        }
        let input = path_arg(b.expr(&m.args[0])?, &m.args[0])?;
        let appended = sdk(b, "fs", "append_os", &[&local.code, &input], Ty::OsString);
        Ok(format!("{indent}{} = {};\n", local.code, appended.code))
    })())
}
