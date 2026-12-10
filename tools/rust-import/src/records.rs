// SPDX-License-Identifier: GPL-3.0-only
//! Value types declared in the Rust source. Resolve only types used by selected
//! functions so a module can be ported while it still contains unsupported types.
use super::*;
use syn::{Attribute, Fields, Generics, Member, Path, PathArguments};

enum Payload {
    Unit,
    Tuple(Vec<Ty>),
    Named(Vec<(String, Ty)>),
}

impl Payload {
    fn read(fields: &Fields) -> Result<Self> {
        let mut names = BTreeSet::new();
        let mut named = Vec::new();
        let mut tuple = Vec::new();
        for field in fields {
            check_attrs(&field.attrs, false)?;
            let ty = rust_type(&field.ty)?;
            if ty.has_named_ref() {
                return fail(field, "borrowed named types are unsupported in fields");
            }
            if let Some(id) = &field.ident {
                let n = name(id)?;
                if !names.insert(n.clone()) {
                    return fail(id, "duplicate field");
                }
                named.push((n, ty));
            } else {
                tuple.push(ty);
            }
        }
        Ok(match fields {
            Fields::Unit => Self::Unit,
            Fields::Named(_) => Self::Named(named),
            Fields::Unnamed(_) => Self::Tuple(tuple),
        })
    }

    fn render(&self) -> String {
        match self {
            Self::Unit => String::new(),
            Self::Tuple(types) => format!(
                "({})",
                types.iter().map(Ty::rv).collect::<Vec<_>>().join(", ")
            ),
            Self::Named(fields) => format!("{{ {} }}", render_fields(fields)),
        }
    }
}

fn render_fields(fields: &[(String, Ty)]) -> String {
    fields
        .iter()
        .map(|(n, t)| format!("{} {n}", t.rv()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn check_attrs(attrs: &[Attribute], derive_allowed: bool) -> Result<()> {
    for attr in attrs {
        if attr.path().is_ident("doc") {
            continue;
        }
        if derive_allowed && attr.path().is_ident("derive") {
            let traits = attr.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)?;
            if traits.iter().all(|p| {
                [
                    "Debug",
                    "Clone",
                    "Copy",
                    "PartialEq",
                    "Eq",
                    "Default",
                    "PartialOrd",
                    "Ord",
                    "Hash",
                ]
                .iter()
                .any(|t| p.is_ident(t))
            }) {
                continue;
            }
        }
        return fail(
            attr,
            "unsupported type, representation, field or derive attribute",
        );
    }
    Ok(())
}

enum Definition {
    Struct(Vec<(String, Ty)>),
    Enum(Vec<(String, Payload)>),
}

fn plain_type(id: &Ident, attrs: &[Attribute], generics: &Generics) -> Result<()> {
    let n = name(id)?;
    if !n.starts_with(|c: char| c.is_ascii_uppercase()) {
        return fail(
            id,
            "imported type names must begin with an uppercase letter",
        );
    }
    if matches!(
        n.as_str(),
        "Vec"
            | "Result"
            | "Option"
            | "String"
            | "Space"
            | "Mount"
            | "Path"
            | "PathBuf"
            | "OsStr"
            | "Some"
            | "Ok"
            | "None"
            | "Err"
    ) {
        return fail(
            id,
            "type name conflicts with a built-in type or constructor",
        );
    }
    if !generics.params.is_empty() || generics.where_clause.is_some() {
        return fail(generics, "generic data type declarations are unsupported");
    }
    check_attrs(attrs, true)
}

fn read_struct(s: &syn::ItemStruct) -> Result<Definition> {
    plain_type(&s.ident, &s.attrs, &s.generics)?;
    match Payload::read(&s.fields)? {
        Payload::Named(fields) => Ok(Definition::Struct(fields)),
        _ => fail(s, "expected a struct with named fields"),
    }
}

fn read_enum(e: &syn::ItemEnum) -> Result<Definition> {
    plain_type(&e.ident, &e.attrs, &e.generics)?;
    let mut variants = Vec::new();
    for v in &e.variants {
        check_attrs(&v.attrs, false)?;
        if v.discriminant.is_some() {
            return fail(v, "explicit enum discriminants are unsupported");
        }
        let id = name(&v.ident)?;
        if variants.iter().any(|(n, _)| n == &id) {
            return fail(v, "duplicate enum variant");
        }
        variants.push((id, Payload::read(&v.fields)?));
    }
    Ok(Definition::Enum(variants))
}

pub(super) struct Registry {
    defs: BTreeMap<String, Result<Definition>>,
}

impl Registry {
    pub(super) fn collect(file: &syn::File) -> Result<Self> {
        let mut defs = BTreeMap::new();
        for item in &file.items {
            let (id, def) = match item {
                Item::Struct(s) => (&s.ident, read_struct(s)),
                Item::Enum(e) => (&e.ident, read_enum(e)),
                _ => continue,
            };
            let entry = defs.entry(id.to_string());
            use std::collections::btree_map::Entry;
            match entry {
                Entry::Vacant(v) => {
                    v.insert(def);
                }
                Entry::Occupied(mut o) => {
                    let _ = o.insert(fail(id, "conflicting data type declarations"));
                }
            }
        }
        // A hand-written trait implementation can change observable behavior,
        // including running a destructor whenever a value leaves a scope.
        for item in &file.items {
            if let Item::Impl(implementation) = item {
                if implementation.trait_.is_some() {
                    if let Type::Path(t) = &*implementation.self_ty {
                        if let Some(last) = t.path.segments.last() {
                            if let Some(def) = defs.get_mut(&last.ident.to_string()) {
                                *def = fail(
                                    implementation,
                                    "types with manual trait implementations are unsupported",
                                );
                            }
                        }
                    }
                }
            }
        }
        Ok(Self { defs })
    }

    pub(super) fn type_named(&self, name: &str) -> bool {
        self.defs.contains_key(name)
    }

    fn definition(&self, n: &str) -> Result<&Definition> {
        self.defs
            .get(n)
            .ok_or_else(|| {
                Error::new(
                    proc_macro2::Span::call_site(),
                    format!("unknown data type {n}"),
                )
            })?
            .as_ref()
            .map_err(Clone::clone)
    }

    fn payload(&self, n: &str, v: &str, at: impl Spanned) -> Result<&Payload> {
        if let Definition::Enum(variants) = self.definition(n)? {
            if let Some((_, p)) = variants.iter().find(|(name, _)| name == v) {
                return Ok(p);
            }
        }
        fail(at, "unknown enum variant")
    }

    fn fields(&self, n: &str, variant: Option<&str>, at: &Path) -> Result<&[(String, Ty)]> {
        if let Some(v) = variant {
            if let Payload::Named(f) = self.payload(n, v, at)? {
                return Ok(f);
            }
        } else if let Definition::Struct(f) = self.definition(n)? {
            return Ok(f);
        }
        fail(at, "expected named fields")
    }

    pub(super) fn emit_for(&self, tys: &[Ty], all: bool) -> Result<String> {
        fn visit_ty(t: &Ty, names: &mut BTreeSet<String>) {
            match t {
                Ty::Named(n) | Ty::NamedRef(n) => {
                    names.insert(n.clone());
                }
                Ty::Vec(t) | Ty::Option(t) => visit_ty(t, names),
                Ty::Result(a, b) => {
                    visit_ty(a, names);
                    visit_ty(b, names);
                }
                _ => {}
            }
        }
        let mut pending = BTreeSet::new();
        if all {
            pending.extend(self.defs.keys().cloned());
        }
        for t in tys {
            visit_ty(t, &mut pending);
        }
        let mut written = BTreeSet::new();
        let mut out = String::new();
        while let Some(n) = pending.pop_first() {
            if !written.insert(n.clone()) {
                continue;
            }
            match self.definition(&n)? {
                Definition::Struct(fields) => {
                    for (_, ty) in fields {
                        visit_ty(ty, &mut pending);
                    }
                    out.push_str(&format!("struct {n}({});\n\n", render_fields(fields)));
                }
                Definition::Enum(variants) => {
                    out.push_str(&format!("enum {n} {{\n"));
                    for (v, payload) in variants {
                        match payload {
                            Payload::Named(fields) => {
                                for (_, ty) in fields {
                                    visit_ty(ty, &mut pending);
                                }
                            }
                            Payload::Tuple(types) => {
                                for ty in types {
                                    visit_ty(ty, &mut pending);
                                }
                            }
                            Payload::Unit => {}
                        }
                        out.push_str(&format!("    {v}{},\n", payload.render()));
                    }
                    out.push_str("}\n\n");
                }
            }
        }
        Ok(out)
    }
}

fn segments(reg: &Registry, path: &Path) -> Option<(String, Option<String>)> {
    if path.leading_colon.is_some()
        || !(1..=2).contains(&path.segments.len())
        || path
            .segments
            .iter()
            .any(|s| !matches!(s.arguments, PathArguments::None))
    {
        return None;
    }
    let n = path.segments[0].ident.to_string();
    reg.type_named(&n)
        .then(|| (n, path.segments.get(1).map(|s| s.ident.to_string())))
}

fn field<'a>(fields: &'a [(String, Ty)], member: &Member) -> Result<(String, &'a Ty)> {
    let Member::Named(id) = member else {
        return fail(member, "expected a named field");
    };
    let n = name(id)?;
    let (_, ty) = fields
        .iter()
        .find(|(f, _)| f == &n)
        .ok_or_else(|| Error::new(id.span(), format!("unknown field {n}")))?;
    Ok((n, ty))
}

pub(super) fn expr(b: &Body, e: &Expr) -> Option<Result<Value>> {
    match e {
        Expr::Reference(r) if r.attrs.is_empty() && r.mutability.is_none() => {
            let value = b.expr(&r.expr).ok()?;
            let Ty::Named(n) = value.ty else { return None };
            Some(Ok(Value {
                code: value.code,
                ty: Ty::NamedRef(n),
            }))
        }
        Expr::Struct(s) if s.attrs.is_empty() && s.qself.is_none() => {
            let (n, v) = segments(b.registry, &s.path)?;
            Some((|| {
                if s.rest.is_some() {
                    return fail(s, "struct update syntax is unsupported");
                }
                let fields = b.registry.fields(&n, v.as_deref(), &s.path)?;
                let mut seen = BTreeSet::new();
                let mut values = Vec::new();
                // Named construction evaluates initializers in original source order.
                for f in &s.fields {
                    check_attrs(&f.attrs, false)?;
                    let (key, t) = field(fields, &f.member)?;
                    if !seen.insert(key.clone()) {
                        return fail(f, "duplicate field initializer");
                    }
                    values.push(format!("{key}: {}", b.expected(&f.expr, t)?.code));
                }
                if seen.len() != fields.len() {
                    return fail(s, "missing field initializer");
                }
                let prefix = v.map_or(n.clone(), |v| format!("{n}::{v}"));
                Ok(Value {
                    code: format!("{prefix}::{{ {} }}", values.join(", ")),
                    ty: Ty::Named(n),
                })
            })())
        }
        Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() => {
            let (n, Some(v)) = segments(b.registry, &p.path)? else {
                return None;
            };
            Some((|| {
                if !matches!(b.registry.payload(&n, &v, p)?, Payload::Unit) {
                    return fail(p, "variant requires payload");
                }
                Ok(Value {
                    code: format!("{n}::{v}"),
                    ty: Ty::Named(n),
                })
            })())
        }
        Expr::Call(c) if c.attrs.is_empty() => {
            let Expr::Path(ref p) = *c.func else {
                return None;
            };
            if !p.attrs.is_empty() || p.qself.is_some() {
                return None;
            }
            if p.path.segments.len() == 2
                && p.path.segments[0].ident == "Vec"
                && p.path.segments[1].ident == "new"
                && p.path.leading_colon.is_none()
                && p.path
                    .segments
                    .iter()
                    .all(|s| matches!(s.arguments, PathArguments::None))
                && c.args.is_empty()
            {
                return Some(Ok(Value {
                    code: "[]".into(),
                    ty: Ty::Vec(Box::new(Ty::Unknown)),
                }));
            }
            let (n, Some(v)) = segments(b.registry, &p.path)? else {
                return None;
            };
            Some((|| {
                let Payload::Tuple(fields) = b.registry.payload(&n, &v, p)? else {
                    return fail(c, "expected tuple variant");
                };
                if c.args.len() != fields.len() {
                    return fail(c, "wrong number of variant arguments");
                }
                let values = c
                    .args
                    .iter()
                    .zip(fields)
                    .map(|(e, t)| b.expected(e, t).map(|v| v.code))
                    .collect::<Result<Vec<_>>>()?;
                Ok(Value {
                    code: format!("{n}::{v}({})", values.join(", ")),
                    ty: Ty::Named(n),
                })
            })())
        }
        Expr::Field(f) if f.attrs.is_empty() && matches!(f.member, Member::Named(_)) => {
            Some((|| {
                let value = b.expr(&f.base)?;
                let (n, borrowed) = match &value.ty {
                    Ty::Named(n) => (n, false),
                    Ty::NamedRef(n) => (n, true),
                    _ => return fail(f, "field access requires a named struct"),
                };
                let Definition::Struct(fields) = b.registry.definition(n)? else {
                    return fail(f, "enum values require a match before field access");
                };
                let (key, ty) = field(fields, &f.member)?;
                if borrowed
                    && !matches!(
                        ty,
                        Ty::Bool | Ty::Int | Ty::Byte | Ty::Usize | Ty::StaticText | Ty::Unit
                    )
                {
                    return fail(
                        f,
                        "only Copy scalar fields can be read through a borrowed struct",
                    );
                }
                Ok(Value {
                    code: format!("({}).{key}", value.code),
                    ty: ty.clone(),
                })
            })())
        }
        Expr::Macro(m) if m.attrs.is_empty() && m.mac.path.is_ident("vec") => Some((|| {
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
        Expr::MethodCall(m)
            if m.attrs.is_empty()
                && m.args.is_empty()
                && m.turbofish.is_none()
                && (m.method == "len" || m.method == "is_empty") =>
        {
            let value = b.expr(&m.receiver).ok()?;
            if !matches!(value.ty, Ty::Vec(_)) {
                return None;
            }
            let code = format!("list_len({})", value.code);
            Some(Ok(if m.method == "len" {
                Value {
                    code,
                    ty: Ty::Usize,
                }
            } else {
                Value {
                    code: format!("({code} == 0)"),
                    ty: Ty::Bool,
                }
            }))
        }
        _ => None,
    }
}

pub(super) type Bindings = Vec<(String, Ty)>;

pub(super) fn pattern(
    reg: &Registry,
    constants: &constants::Constants,
    pat: &Pat,
    ty: &Ty,
) -> Option<Result<(String, Bindings)>> {
    let Ty::Named(n) = ty else {
        return None;
    };
    fn bind(
        constants: &constants::Constants,
        p: &Pat,
        t: &Ty,
        bindings: &mut Bindings,
    ) -> Result<String> {
        match p {
            Pat::Wild(w) if w.attrs.is_empty() => Ok("_".into()),
            Pat::Ident(i)
                if i.attrs.is_empty()
                    && i.by_ref.is_none()
                    && i.mutability.is_none()
                    && i.subpat.is_none() =>
            {
                let id = constants.payload_binding(&i.ident)?;
                if bindings.iter().any(|(k, _)| k == &id) {
                    return fail(i, "duplicate pattern binding");
                }
                bindings.push((id.clone(), t.clone()));
                Ok(parameter_spelling(&id))
            }
            _ => fail(p, "expected a binding or _ in a variant payload"),
        }
    }
    Some((|| {
        if let Pat::Wild(w) = pat {
            if w.attrs.is_empty() {
                return Ok(("_".into(), vec![]));
            }
        }
        let path = match pat {
            Pat::Path(p) if p.qself.is_none() && p.attrs.is_empty() => &p.path,
            Pat::TupleStruct(p) if p.qself.is_none() && p.attrs.is_empty() => &p.path,
            Pat::Struct(p) if p.qself.is_none() && p.attrs.is_empty() => &p.path,
            _ => return fail(pat, "expected a named data type pattern"),
        };
        let (owner, variant) = segments(reg, path).ok_or_else(|| {
            Error::new(path.span(), "expected a qualified enum variant or a struct")
        })?;
        if &owner != n {
            return fail(path, "pattern belongs to a different type");
        }
        let prefix = variant
            .as_ref()
            .map_or(owner.clone(), |v| format!("{owner}::{v}"));
        let mut bindings = vec![];
        let code = match pat {
            Pat::Path(p) => {
                let Some(v) = variant.as_deref() else {
                    return fail(p, "expected a unit variant");
                };
                if !matches!(reg.payload(n, v, p)?, Payload::Unit) {
                    return fail(p, "expected a unit variant");
                }
                prefix
            }
            Pat::TupleStruct(p) => {
                let Some(v) = variant.as_deref() else {
                    return fail(p, "expected a tuple variant");
                };
                let Payload::Tuple(types) = reg.payload(n, v, p)? else {
                    return fail(p, "expected a tuple variant");
                };
                if p.elems.len() != types.len() {
                    return fail(p, "wrong number of payload patterns");
                }
                let args = p
                    .elems
                    .iter()
                    .zip(types)
                    .map(|(a, t)| bind(constants, a, t, &mut bindings))
                    .collect::<Result<Vec<_>>>()?;
                format!("{prefix}({})", args.join(", "))
            }
            Pat::Struct(p) => {
                let fields = reg.fields(n, variant.as_deref(), path)?;
                let mut named = BTreeMap::new();
                for f in &p.fields {
                    check_attrs(&f.attrs, false)?;
                    let (field, t) = field(fields, &f.member)?;
                    if named
                        .insert(field, bind(constants, &f.pat, t, &mut bindings)?)
                        .is_some()
                    {
                        return fail(f, "duplicate field pattern");
                    }
                }
                let mut parts = vec![];
                for (k, _) in fields {
                    let binding = match named.remove(k) {
                        Some(binding) => binding,
                        None if p.rest.is_some() => "_".into(),
                        None => return fail(p, "missing field pattern"),
                    };
                    parts.push(format!("{k}: {binding}"));
                }
                format!("{prefix}::{{ {} }}", parts.join(", "))
            }
            _ => unreachable!(),
        };
        Ok((code, bindings))
    })())
}
