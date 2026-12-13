// SPDX-License-Identifier: GPL-3.0-only
use super::*;

pub(super) fn expr(b: &Body, e: &Expr) -> Option<Result<Value>> {
    match e {
        Expr::Call(c) if c.attrs.is_empty() && c.args.is_empty() => {
            let Expr::Path(p) = &*c.func else { return None };
            if !p.attrs.is_empty() || p.qself.is_some() || p.path.leading_colon.is_some() {
                return None;
            }
            let mut segments = p.path.segments.iter();
            let vector = segments.next()?;
            let constructor = segments.next()?;
            if segments.next().is_some()
                || vector.ident != "Vec"
                || constructor.ident != "new"
                || !constructor.arguments.is_empty()
            {
                return None;
            }
            match &vector.arguments {
                syn::PathArguments::None => Some(Ok(Value {
                    code: "[]".into(),
                    ty: Ty::Vec(Box::new(Ty::Unknown)),
                })),
                syn::PathArguments::AngleBracketed(params) if params.args.len() == 1 => {
                    let syn::GenericArgument::Type(ty) = &params.args[0] else {
                        return None;
                    };
                    Some(rust_type(ty, &b.registry.imports).map(|element| Value {
                        code: format!("list<{}>()", element.rv()),
                        ty: Ty::Vec(Box::new(element)),
                    }))
                }
                _ => None,
            }
        }
        Expr::Macro(m) if m.attrs.is_empty() && m.mac.path.is_ident("vec") => Some((|| {
            // Only a top-level semicolon separates the repeated element
            // from its count. Nested vec! and block tokens stay intact.
            if m.mac.tokens.clone().into_iter().any(
                |token| matches!(token, proc_macro2::TokenTree::Punct(p) if p.as_char() == ';'),
            ) {
                let repeat = |input: syn::parse::ParseStream<'_>| -> Result<(Expr, Expr)> {
                    let element = input.parse()?;
                    input.parse::<Token![;]>()?;
                    Ok((element, input.parse()?))
                };
                let (element, count) = repeat.parse2(m.mac.tokens.clone())?;
                let value = b.expr(&element)?;
                let length = b.expected(&count, &Ty::Usize)?;
                return Ok(Value {
                    code: format!("[{}; {}]", value.code, length.code),
                    ty: Ty::Vec(Box::new(value.ty)),
                });
            }
            let args =
                Punctuated::<Expr, Token![,]>::parse_terminated.parse2(m.mac.tokens.clone())?;
            let values = args.iter().map(|a| b.expr(a)).collect::<Result<Vec<_>>>()?;
            let ty = values
                .iter()
                .find(|v| !matches!(v.ty, Ty::IntLiteral | Ty::Unknown))
                .or(values.first())
                .map_or(Ty::Unknown, |v| v.ty.clone());
            if !values.iter().all(|v| ty.accepts(&v.ty)) {
                return fail(m, "mixed vector element types");
            }
            Ok(Value {
                code: format!(
                    "[{}]",
                    values
                        .into_iter()
                        .map(|v| v.code)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                ty: Ty::Vec(Box::new(ty)),
            })
        })()),
        Expr::MethodCall(m) if m.attrs.is_empty() && m.turbofish.is_none() => {
            if (m.method == "copied" || m.method == "cloned") && m.args.is_empty() {
                let read = method(&m.receiver, "first", 0)
                    .or_else(|| method(&m.receiver, "last", 0))
                    .or_else(|| method(&m.receiver, "get", 1))?;
                let list = b.expr(&read.receiver).ok()?;
                let Ty::Vec(element) = list.ty else {
                    return None;
                };
                return Some((|| {
                    if m.method == "copied" && !element.copy_scalar() {
                        return fail(m, "vector copied() requires a scalar element");
                    }
                    let code = if read.method == "get" {
                        let index = b.expected(&read.args[0], &Ty::Usize)?;
                        format!("list_get({}, {})", list.code, index.code)
                    } else {
                        format!("list_{}({})", read.method, list.code)
                    };
                    Ok(Value {
                        code,
                        ty: Ty::Option(element),
                    })
                })());
            }
            let method = m.method.to_string();
            if method == "to_vec" && m.args.is_empty() {
                let Expr::Index(i) = &*m.receiver else {
                    return None;
                };
                let Expr::Range(r) = &*i.index else {
                    return None;
                };
                if !i.attrs.is_empty() {
                    return None;
                }
                return Some((|| {
                    let source = b.expr(&i.expr)?;
                    if !matches!(source.ty, Ty::Vec(_)) {
                        return fail(i, "expected a vector slice");
                    }
                    let bounds = ranges::Slice::parse(b, r)?;
                    Ok(Value {
                        code: format!("({})[{}]", source.code, bounds.spelling()),
                        ty: source.ty,
                    })
                })());
            }
            let mutates = match method.as_str() {
                "len" | "is_empty" | "contains" | "is_sorted" => false,
                "push" | "pop" | "insert" | "remove" | "swap" | "reverse" | "swap_remove"
                | "split_off" | "extend" | "truncate" | "clear" | "sort" | "sort_unstable"
                | "dedup" => true,
                _ => return None,
            };
            let receiver = b.expr(&m.receiver).ok()?;
            let Ty::Vec(element) = receiver.ty else {
                return None;
            };
            if mutates {
                if let Err(error) = require_mutable_vector(b, m, &element) {
                    return Some(Err(error));
                }
            }
            Some(vector_method(b, m, &method, &receiver.code, element))
        }
        _ => None,
    }
}

fn vector_method(
    b: &Body,
    m: &syn::ExprMethodCall,
    method: &str,
    list: &str,
    element: Box<Ty>,
) -> Result<Value> {
    let (code, ty) = match (method, m.args.len()) {
        ("len", 0) => (format!("list_len({list})"), Ty::Usize),
        ("is_empty", 0) => (format!("(list_len({list}) == 0)"), Ty::Bool),
        ("sort" | "sort_unstable" | "is_sorted", 0) => {
            if !matches!(
                *element,
                Ty::Bool
                    | Ty::Byte
                    | Ty::Usize
                    | Ty::I64
                    | Ty::Int
                    | Ty::IntLiteral
                    | Ty::Text
                    | Ty::StaticText
                    | Ty::String
            ) {
                return fail(m, "vector ordering requires integers, booleans or strings");
            }
            let result = if method == "is_sorted" {
                Ty::Bool
            } else {
                Ty::Unit
            };
            (format!("list_{method}({list})"), result)
        }
        ("dedup", 0) => {
            if !element.comparable() {
                return fail(m, "vector dedup requires elements that support equality");
            }
            (format!("list_dedup({list})"), Ty::Unit)
        }
        ("contains", 1) if element.comparable() => {
            let Expr::Reference(item) = &m.args[0] else {
                return fail(&m.args[0], "vector contains expects &value");
            };
            if !item.attrs.is_empty() || item.mutability.is_some() {
                return fail(item, "expected an immutable reference");
            }
            let value = b.expected(&item.expr, &element)?;
            (format!("list_contains({list}, {})", value.code), Ty::Bool)
        }
        ("pop", 0) => (format!("list_pop({list})"), Ty::Option(element)),
        ("insert", 2) => {
            let index = b.expected(&m.args[0], &Ty::Usize)?;
            let value = b.expected(&m.args[1], &element)?;
            (
                format!("list_insert({list}, {}, {})", index.code, value.code),
                Ty::Unit,
            )
        }
        ("remove" | "swap_remove" | "split_off", 1) => {
            let index = b.expected(&m.args[0], &Ty::Usize)?;
            let result = if method == "split_off" {
                Ty::Vec(element)
            } else {
                *element
            };
            (format!("list_{method}({list}, {})", index.code), result)
        }
        ("swap", 2) => {
            let first = b.expected(&m.args[0], &Ty::Usize)?;
            let second = b.expected(&m.args[1], &Ty::Usize)?;
            (
                format!("list_swap({list}, {}, {})", first.code, second.code),
                Ty::Unit,
            )
        }
        ("reverse", 0) => (format!("list_reverse({list})"), Ty::Unit),
        ("clear", 0) => (format!("list_truncate({list}, 0)"), Ty::Unit),
        ("push" | "extend" | "truncate", 1) => {
            let (operation, expected) = match method {
                "extend" => ("list_extend", Ty::Vec(element)),
                "truncate" => ("list_truncate", Ty::Usize),
                _ => ("push", *element),
            };
            let argument = b.expected(&m.args[0], &expected)?;
            (format!("{operation}({list}, {})", argument.code), Ty::Unit)
        }
        _ => return fail(m, "unsupported vector method arguments"),
    };
    Ok(Value { code, ty })
}

fn require_mutable_vector(b: &Body, m: &syn::ExprMethodCall, element: &Ty) -> Result<()> {
    let local = match &*m.receiver {
        Expr::Path(p) => p
            .path
            .get_ident()
            .and_then(|id| b.vars.get(&id.to_string())),
        _ => None,
    };
    if !local.is_some_and(|binding| binding.mutable) {
        return fail(&m.receiver, "vector updates require a mutable local");
    }
    if *element == Ty::Unknown {
        return fail(&m.receiver, "give the vector an explicit element type");
    }
    Ok(())
}
