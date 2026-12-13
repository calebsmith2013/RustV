// SPDX-License-Identifier: GPL-3.0-only
use super::*;

pub(super) fn constructor(
    e: &Expr,
    expected: Option<&Ty>,
    imports: &Imports,
) -> Option<Result<Value>> {
    let Expr::Call(call) = e else { return None };
    let Expr::Path(path) = &*call.func else {
        return None;
    };
    if !call.attrs.is_empty()
        || !call.args.is_empty()
        || path.qself.is_some()
        || !path.attrs.is_empty()
    {
        return None;
    }
    let method = path.path.segments.last()?;
    if method.ident != "new" || !method.arguments.is_empty() {
        return None;
    }
    let mut owner = path.path.clone();
    owner.segments.pop();
    owner.segments.pop_punct();
    let segment = owner.segments.last()?;
    if segment.ident != "BTreeMap" && segment.ident != "BTreeSet" {
        return None;
    }
    let ty = if segment.arguments.is_empty() {
        let name = path_name(&owner);
        let absolute = owner.leading_colon.is_some();
        let set = imports.is_btree_set(&name, absolute);
        if !set && !imports.is_btree_map(&name, absolute) {
            return None;
        }
        expected
            .filter(|ty| matches!((set, ty), (true, Ty::Set(_)) | (false, Ty::Map(_, _))))
            .cloned()
            .ok_or_else(|| {
                Error::new(
                    call.span(),
                    if set {
                        "give the set an explicit element type"
                    } else {
                        "give the map an explicit key and value type"
                    },
                )
            })
    } else {
        rust_type(
            &Type::Path(syn::TypePath {
                qself: None,
                path: owner,
            }),
            imports,
        )
    };
    Some(ty.map(|ty| Value {
        code: format!("{}()", ty.rv()),
        ty,
    }))
}

// String keys and set elements also accept a borrowed str.
fn lookup_key(b: &Body, expr: &Expr, key: &Ty) -> Result<String> {
    if let Expr::Reference(r) = expr {
        if r.attrs.is_empty() && r.mutability.is_none() {
            return b.expected(&r.expr, key).map(|v| v.code);
        }
    }
    let borrowed = b.expr(expr)?;
    if matches!(
        (key, &borrowed.ty),
        (Ty::String, Ty::Text | Ty::StaticText) | (Ty::Byte, Ty::ByteRef)
    ) {
        return Ok(borrowed.code);
    }
    fail(expr, "lookup expects an immutable key reference")
}

fn other_set(b: &Body, expr: &Expr, ty: &Ty) -> Result<String> {
    if let Expr::Reference(r) = expr {
        if r.attrs.is_empty() && r.mutability.is_none() {
            return b.expected(&r.expr, ty).map(|value| value.code);
        }
    }
    fail(
        expr,
        "expected an immutable reference to a set of the same type",
    )
}

// These Rust methods produce borrowed iterators. A RustV loop consumes
// the ordered set directly, so only lower them in a loop position.
pub(super) fn set_iter(b: &Body, e: &Expr) -> Option<Result<Value>> {
    let Expr::MethodCall(call) = e else {
        return None;
    };
    if !call.attrs.is_empty() || call.turbofish.is_some() || call.args.len() != 1 {
        return None;
    }
    let name = call.method.to_string();
    if !matches!(
        name.as_str(),
        "union" | "intersection" | "difference" | "symmetric_difference"
    ) {
        return None;
    }
    Some((|| {
        let left = b.expr(&call.receiver)?;
        if !matches!(left.ty, Ty::Set(_)) {
            return fail(&call.receiver, "expected an ordered set");
        }
        let right = other_set(b, &call.args[0], &left.ty)?;
        Ok(Value {
            code: format!("set_{name}({}, {right})", left.code),
            ty: left.ty,
        })
    })())
}

fn mutable_local(b: &Body, receiver: &Expr, kind: &str) -> Result<()> {
    let local = match receiver {
        Expr::Path(p) => p
            .path
            .get_ident()
            .and_then(|id| b.vars.get(&id.to_string())),
        _ => None,
    };
    if !local.is_some_and(|binding| binding.mutable) {
        return fail(receiver, &format!("{kind} updates require a mutable local"));
    }
    Ok(())
}

fn set_method(b: &Body, call: &syn::ExprMethodCall, set: &Value, elem: &Ty) -> Result<Value> {
    let op = call.method.to_string();
    let name = &set.code;
    if matches!(op.as_str(), "remove" | "insert" | "clear") {
        mutable_local(b, &call.receiver, "set")?;
    }
    let (code, ty) = match (op.as_str(), call.args.len()) {
        ("clear", 0) => (format!("set_clear({name})"), Ty::Unit),
        ("len", 0) => (format!("set_len({name})"), Ty::Usize),
        ("is_empty", 0) => (format!("(set_len({name}) == 0)"), Ty::Bool),
        ("insert", 1) => {
            let item = b.expected(&call.args[0], elem)?;
            (format!("set_insert({name}, {})", item.code), Ty::Bool)
        }
        ("contains" | "remove", 1) => {
            let item = lookup_key(b, &call.args[0], elem)?;
            (format!("set_{op}({name}, {item})"), Ty::Bool)
        }
        ("is_subset" | "is_disjoint", 1) => {
            let other = other_set(b, &call.args[0], &set.ty)?;
            (format!("set_{op}({name}, {other})"), Ty::Bool)
        }
        _ => return fail(call, "unsupported ordered set method or arguments"),
    };
    Ok(Value { code, ty })
}

pub(super) fn expr(b: &Body, e: &Expr) -> Option<Result<Value>> {
    if let Some(value) = constructor(e, None, &b.registry.imports) {
        return Some(value);
    }
    let Expr::MethodCall(call) = e else {
        return None;
    };
    if !call.attrs.is_empty() || call.turbofish.is_some() {
        return None;
    }
    let method_name = call.method.to_string();
    let get = if matches!(method_name.as_str(), "copied" | "cloned") && call.args.is_empty() {
        Some(method(&call.receiver, "get", 1)?)
    } else {
        None
    };
    if get.is_none()
        && !matches!(
            method_name.as_str(),
            "clear"
                | "len"
                | "is_empty"
                | "contains_key"
                | "remove"
                | "insert"
                | "contains"
                | "is_subset"
                | "is_disjoint"
        )
    {
        return None;
    }
    let receiver = get.map_or(&*call.receiver, |m| &*m.receiver);
    let table = b.expr(receiver).ok()?;
    if let Ty::Set(elem) = &table.ty {
        return Some(set_method(b, call, &table, elem));
    }
    let Ty::Map(key, value) = table.ty else {
        return None;
    };
    let name = table.code;
    Some((|| {
        if let Some(get) = get {
            if method_name == "copied" && !value.copy_scalar() {
                return fail(call, "map get().copied() requires a scalar value");
            }
            let key = lookup_key(b, &get.args[0], &key)?;
            return Ok(Value {
                code: format!("map_get({name}, {key})"),
                ty: Ty::Option(value),
            });
        }
        if matches!(method_name.as_str(), "remove" | "insert" | "clear") {
            mutable_local(b, receiver, "map")?;
        }
        let (code, ty) = match (method_name.as_str(), call.args.len()) {
            ("clear", 0) => (format!("map_clear({name})"), Ty::Unit),
            ("len", 0) => (format!("map_len({name})"), Ty::Usize),
            ("is_empty", 0) => (format!("(map_len({name}) == 0)"), Ty::Bool),
            ("contains_key", 1) => {
                let key = lookup_key(b, &call.args[0], &key)?;
                (format!("map_contains({name}, {key})"), Ty::Bool)
            }
            ("insert", 2) => {
                let k = b.expected(&call.args[0], &key)?;
                let v = b.expected(&call.args[1], &value)?;
                (
                    format!("map_set({name}, {}, {})", k.code, v.code),
                    Ty::Option(value),
                )
            }
            ("remove", 1) => {
                let key = lookup_key(b, &call.args[0], &key)?;
                (format!("map_take({name}, {key})"), Ty::Option(value))
            }
            _ => return fail(call, "unsupported ordered map method or arguments"),
        };
        Ok(Value { code, ty })
    })())
}
