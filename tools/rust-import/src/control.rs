// SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn simple_id(e: &Expr) -> Option<&Ident> {
    match e {
        Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() => p.path.get_ident(),
        _ => None,
    }
}

fn constructor(path: &syn::Path, constants: &constants::Constants) -> Option<&'static str> {
    if path.segments.iter().any(|s| !s.arguments.is_empty()) {
        return None;
    }
    if let Some(id) = path.get_ident() {
        if !constants.prelude_name(id) {
            return None;
        }
    }
    let names = path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::");
    match names.as_str() {
        "Some" | "Option::Some" | "std::option::Option::Some" | "core::option::Option::Some" => {
            Some("some")
        }
        "None" | "Option::None" | "std::option::Option::None" | "core::option::Option::None" => {
            Some("none")
        }
        "Ok" | "Result::Ok" | "std::result::Result::Ok" | "core::result::Result::Ok" => Some("ok"),
        "Err" | "Result::Err" | "std::result::Result::Err" | "core::result::Result::Err" => {
            Some("err")
        }
        _ => None,
    }
}

fn ctor(e: &Expr, constants: &constants::Constants) -> Option<&'static str> {
    match e {
        Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() => constructor(&p.path, constants),
        _ => None,
    }
}

pub(super) fn simple_pat(p: &Pat) -> Result<&syn::PatIdent> {
    match p {
        Pat::Ident(i) if i.attrs.is_empty() && i.by_ref.is_none() && i.subpat.is_none() => Ok(i),
        _ => fail(p, "expected a simple binding"),
    }
}

impl Body<'_> {
    pub(super) fn control_expr(&self, e: &Expr) -> Option<Result<Value>> {
        let make = |code: String, ty: Ty| Ok(Value { code, ty });
        match e {
            Expr::Tuple(t) if t.attrs.is_empty() && t.elems.is_empty() => {
                Some(make("()".into(), Ty::Unit))
            }
            Expr::Path(_) if ctor(e, self.constants) == Some("none") => {
                Some(make("none()".into(), Ty::Option(Box::new(Ty::Unknown))))
            }
            Expr::Call(c)
                if c.attrs.is_empty()
                    && matches!(ctor(&c.func, self.constants), Some("some" | "ok" | "err")) =>
            {
                Some((|| {
                    if c.args.len() != 1 {
                        return fail(c, "variant expects one payload");
                    }
                    let arg = self.expr(&c.args[0])?;
                    let n = ctor(&c.func, self.constants).unwrap();
                    let ty = match n {
                        "some" => Ty::Option(Box::new(arg.ty)),
                        "ok" => Ty::Result(Box::new(arg.ty), Box::new(Ty::Unknown)),
                        _ => Ty::Result(Box::new(Ty::Unknown), Box::new(arg.ty)),
                    };
                    make(format!("{}({})", n, arg.code), ty)
                })())
            }
            Expr::Try(t) if t.attrs.is_empty() => Some((|| {
                let v = self.expr(&t.expr)?;
                let ty = match (&self.signature.result, v.ty) {
                    (Ty::Option(_), Ty::Option(a)) => *a,
                    (Ty::Result(_, target), Ty::Result(a, err)) if target.accepts(&err) => *a,
                    _ => return fail(t, "? requires a compatible Option or Result return type"),
                };
                make(format!("{}?", v.code), ty)
            })()),
            Expr::MethodCall(m)
                if m.attrs.is_empty()
                    && m.turbofish.is_none()
                    && matches!(
                        m.method.to_string().as_str(),
                        "then_some"
                            | "is_some"
                            | "is_none"
                            | "is_ok"
                            | "is_err"
                            | "unwrap_or"
                            | "ok_or"
                    ) =>
            {
                Some((|| {
                    let v = self.expr(&m.receiver)?;
                    let method = m.method.to_string();
                    match (method.as_str(), v.ty, m.args.len()) {
                        ("then_some", Ty::Bool, 1) => {
                            let a = self.expr(&m.args[0])?;
                            make(
                                format!("bool_then_some({}, {})", v.code, a.code),
                                Ty::Option(Box::new(a.ty)),
                            )
                        }
                        ("unwrap_or", Ty::Option(t), 1) => {
                            let a = self.expected(&m.args[0], &t)?;
                            make(format!("option_unwrap_or({}, {})", v.code, a.code), *t)
                        }
                        ("ok_or", Ty::Option(t), 1) => {
                            let a = self.expr(&m.args[0])?;
                            make(
                                format!("option_ok_or({}, {})", v.code, a.code),
                                Ty::Result(t, Box::new(a.ty)),
                            )
                        }
                        ("is_some" | "is_none", Ty::Option(_), 0)
                        | ("is_ok" | "is_err", Ty::Result(_, _), 0) => {
                            make(format!("{method}({})", v.code), Ty::Bool)
                        }
                        _ => fail(m, "unsupported receiver or argument count for method"),
                    }
                })())
            }
            Expr::Match(m) if m.attrs.is_empty() => Some(self.match_value(m)),
            Expr::If(i) if i.attrs.is_empty() => Some((|| {
                let (c, yes) = self.condition(&i.cond)?;
                let yes = yes.single_value(&i.then_branch)?;
                let Some((_, other)) = &i.else_branch else {
                    return fail(i, "value-producing if requires else");
                };
                let no = self.expr(other)?;
                let ty = yes
                    .ty
                    .unify(&no.ty)
                    .ok_or_else(|| Error::new(i.span(), "incompatible if branches"))?;
                make(
                    format!("if {c} {{ {} }} else {{ {} }}", yes.code, no.code),
                    ty,
                )
            })()),
            Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
                Some(self.single_value(&b.block))
            }
            _ => None,
        }
    }

    fn single_value(&self, b: &Block) -> Result<Value> {
        match b.stmts.as_slice() {
            [Stmt::Expr(e, None)] => self.expr(e),
            _ => fail(b, "value block requires one expression"),
        }
    }

    pub(super) fn bind(&mut self, id: &Ident, ty: Ty, mutable: bool) -> Result<String> {
        let n = self.constants.binding(id)?;
        let code = if self.vars.contains_key(&n) {
            self.fresh()
        } else {
            parameter_spelling(&n)
        };
        self.vars.insert(
            n,
            Local {
                code: code.clone(),
                ty,
                mutable,
            },
        );
        Ok(code)
    }

    fn condition(&self, expr: &Expr) -> Result<(String, Self)> {
        if let Expr::Let(l) = expr {
            if !l.attrs.is_empty() {
                return fail(l, "unsupported let condition");
            }
            let v = self.expr(&l.expr)?;
            let mut scope = self.clone();
            let (p, _) = scope.variant(&l.pat, &v.ty)?;
            Ok((format!("let {p} = {}", v.code), scope))
        } else {
            Ok((self.expected(expr, &Ty::Bool)?.code, self.clone()))
        }
    }

    fn variant(&mut self, p: &Pat, ty: &Ty) -> Result<(String, String)> {
        if let Some(result) = records::pattern(self.registry, self.constants, p, ty) {
            let (code, bindings) = result?;
            for (n, t) in bindings {
                self.vars.insert(
                    n.clone(),
                    Local {
                        ty: t,
                        code: parameter_spelling(&n),
                        mutable: false,
                    },
                );
            }
            return Ok((code.clone(), code));
        }
        let absent = matches!(p,Pat::Ident(i) if i.ident=="None" && self.constants.prelude_name(&i.ident) && i.attrs.is_empty() && i.by_ref.is_none() && i.mutability.is_none() && i.subpat.is_none())
            || matches!(p,Pat::Path(n) if n.qself.is_none() && n.attrs.is_empty() && constructor(&n.path,self.constants)==Some("none"));
        if absent && matches!(ty, Ty::Option(_)) {
            return Ok(("none()".into(), "none".into()));
        }
        let Pat::TupleStruct(v) = p else {
            return fail(p, "unsupported variant pattern");
        };
        if !v.attrs.is_empty() || v.elems.len() != 1 || v.qself.is_some() {
            return fail(p, "expected one variant binding");
        }
        let n = constructor(&v.path, self.constants).unwrap_or_default();
        let inner = match (n, ty) {
            ("some", Ty::Option(a)) | ("ok", Ty::Result(a, _)) | ("err", Ty::Result(_, a)) => {
                a.as_ref()
            }
            _ => return fail(p, "pattern differs from matched type"),
        };
        let binding = match &v.elems[0] {
            Pat::Wild(w) if w.attrs.is_empty() => "_".into(),
            arg => {
                let i = simple_pat(arg)?;
                if i.mutability.is_some() {
                    return fail(i, "mutable pattern payload unsupported");
                }
                self.constants.payload_binding(&i.ident)?;
                self.bind(&i.ident, inner.clone(), false)?
            }
        };
        let kind = n.to_lowercase();
        Ok((format!("{kind}({binding})"), kind))
    }

    pub(super) fn block(&mut self, b: &Block, indent: &str, tail: Option<&Ty>) -> Result<String> {
        let mut out = String::new();
        for (j, s) in b.stmts.iter().enumerate() {
            let last = j + 1 == b.stmts.len();
            if last && tail.is_some() && matches!(s, Stmt::Local(_)) {
                return fail(s, "expected a return value");
            }
            match s {
                Stmt::Local(l) if l.attrs.is_empty() => {
                    let init = l
                        .init
                        .as_ref()
                        .ok_or_else(|| Error::new(l.span(), "local requires an initializer"))?;
                    if init.diverge.is_some() {
                        return fail(l, "let-else unsupported");
                    }
                    let (p, annot) = match &l.pat {
                        Pat::Type(p) if p.attrs.is_empty() => {
                            (&*p.pat, Some(rust_type(&p.ty, &self.registry.imports)?))
                        }
                        _ => (&l.pat, None),
                    };
                    let val = if let Some(t) = &annot {
                        self.expected(&init.expr, t)?
                    } else {
                        self.expr(&init.expr)?
                    };
                    if let Pat::Tuple(t) = p {
                        if !t.attrs.is_empty() || t.elems.len() != 2 || val.ty != Ty::TextPair {
                            return fail(t, "expected a pair of borrowed text values");
                        }
                        let saved = self.fresh();
                        out.push_str(&format!("{indent}let {saved} = {};\n", val.code));
                        for (elem, field) in t.elems.iter().zip(["first", "second"]) {
                            if matches!(elem, Pat::Wild(_)) {
                                continue;
                            }
                            let i = simple_pat(elem)?;
                            let mut_kw = if i.mutability.is_some() { "mut " } else { "" };
                            let local = self.bind(&i.ident, Ty::Text, i.mutability.is_some())?;
                            out.push_str(&format!(
                                "{indent}let {mut_kw}{local} = {saved}.{field};\n"
                            ));
                        }
                        continue;
                    }
                    let i = simple_pat(p)?;
                    // A standalone Rust integer literal defaults to i32; accepting it as u64
                    // could change overflow in subsequent expressions.
                    if val.ty == Ty::IntLiteral && annot.is_none() {
                        return fail(l, "integer local requires an unsigned Rust type");
                    }
                    let mut_kw = if i.mutability.is_some() { "mut " } else { "" };
                    let local = self.bind(&i.ident, val.ty, i.mutability.is_some())?;
                    let annotation = annot.map_or(String::new(), |t| format!(": {}", t.rv()));
                    out.push_str(&format!(
                        "{indent}let {mut_kw}{local}{annotation} = {};\n",
                        val.code
                    ));
                }
                Stmt::Macro(m) if m.attrs.is_empty() => {
                    if last
                        && tail.is_some()
                        && (m.semi_token.is_some() || m.mac.path.is_ident("println"))
                    {
                        return fail(m, "expected a return value");
                    }
                    if m.mac.path.is_ident("println") {
                        out.push_str(&format!("{indent}{}\n", self.print(&m.mac)?.trim()));
                    } else {
                        let e = Expr::Macro(syn::ExprMacro {
                            attrs: Vec::new(),
                            mac: m.mac.clone(),
                        });
                        out.push_str(&self.statement(
                            &e,
                            indent,
                            if last { tail } else { None },
                        )?);
                    }
                }
                Stmt::Expr(Expr::Macro(m), _)
                    if m.attrs.is_empty() && m.mac.path.is_ident("println") =>
                {
                    if last && tail.is_some() {
                        return fail(m, "expected a return value");
                    }
                    out.push_str(&format!("{indent}{}\n", self.print(&m.mac)?.trim()))
                }
                Stmt::Expr(e, semi) => {
                    out.push_str(&self.statement(
                        e,
                        indent,
                        if last && semi.is_none() { tail } else { None },
                    )?);
                    if last && tail.is_some() && semi.is_some() && !matches!(e, Expr::Return(_)) {
                        return fail(e, "function or branch must return a value");
                    }
                }
                _ => return fail(s, "unsupported Rust statement"),
            }
        }
        if b.stmts.is_empty() && tail.is_some() {
            return fail(b, "empty non-unit block");
        }
        Ok(out)
    }

    fn arm(&self, body: &Expr, indent: &str, tail: Option<&Ty>) -> Result<String> {
        if let Expr::Block(b) = body {
            if b.attrs.is_empty() && b.label.is_none() {
                return self.clone().block(&b.block, indent, tail);
            }
        }
        self.statement(body, indent, tail)
    }

    fn statement(&self, e: &Expr, indent: &str, tail: Option<&Ty>) -> Result<String> {
        if tail.is_none() {
            if let Some(s) = paths::statement(self, e, indent) {
                return s;
            }
        }
        let inner = format!("{indent}    ");
        match e {
            Expr::Return(r) if r.attrs.is_empty() => {
                let code = match &r.expr {
                    Some(expr) => format!(" {}", self.expected(expr, &self.signature.result)?.code),
                    None if self.signature.result == Ty::Unit => String::new(),
                    _ => return fail(r, "missing return value"),
                };
                Ok(format!("{indent}return{code};\n"))
            }
            Expr::If(i) if i.attrs.is_empty() => {
                let (guard, mut scope) = self.condition(&i.cond)?;
                let yes = scope.block(&i.then_branch, &inner, tail)?;
                let mut s = format!("{indent}if {guard} {{\n{yes}{indent}}}");
                if let Some((_, other)) = &i.else_branch {
                    if matches!(**other, Expr::If(_)) {
                        s.push_str(&format!(
                            " else {}",
                            self.statement(other, indent, tail)?.trim_start()
                        ));
                    } else {
                        s.push_str(&format!(
                            " else {{\n{}{indent}}}\n",
                            self.arm(other, &inner, tail)?
                        ));
                    }
                } else if tail.is_some() {
                    return fail(i, "returning if requires else");
                } else {
                    s.push('\n');
                }
                Ok(s)
            }
            Expr::Match(m) if m.attrs.is_empty() => self.match_stmt(m, indent, tail),
            Expr::ForLoop(f) if f.attrs.is_empty() && f.label.is_none() && tail.is_none() => {
                iteration::for_loop(self, f, indent)
            }
            Expr::While(w) if w.attrs.is_empty() && w.label.is_none() && tail.is_none() => {
                let (cond, mut scope) = self.condition(&w.cond)?;
                scope.in_loop = true;
                Ok(format!(
                    "{indent}while {cond} {{\n{}{indent}}}\n",
                    scope.block(&w.body, &inner, None)?
                ))
            }
            Expr::Break(b)
                if self.in_loop && b.label.is_none() && b.expr.is_none() && b.attrs.is_empty() =>
            {
                Ok(format!("{indent}break;\n"))
            }
            Expr::Continue(c) if self.in_loop && c.label.is_none() && c.attrs.is_empty() => {
                Ok(format!("{indent}continue;\n"))
            }
            Expr::Assign(a) if a.attrs.is_empty() && tail.is_none() => {
                self.assign(&a.left, &a.right, "=", indent)
            }
            Expr::Binary(b)
                if b.attrs.is_empty()
                    && tail.is_none()
                    && matches!(b.op, BinOp::AddAssign(_) | BinOp::SubAssign(_)) =>
            {
                self.assign(
                    &b.left,
                    &b.right,
                    if matches!(b.op, BinOp::AddAssign(_)) {
                        "+="
                    } else {
                        "-="
                    },
                    indent,
                )
            }
            _ => {
                if let Some(t) = tail {
                    Ok(format!("{indent}return {};\n", self.expected(e, t)?.code))
                } else {
                    let v = self.expr(e)?;
                    Ok(format!("{indent}let {} = {};\n", self.fresh(), v.code))
                }
            }
        }
    }

    fn assign(&self, left: &Expr, right: &Expr, op: &str, indent: &str) -> Result<String> {
        if matches!(left, Expr::Index(_)) {
            return self.assign_element(left, right, op, indent);
        }
        let id = simple_id(left)
            .ok_or_else(|| Error::new(left.span(), "only direct local assignment is supported"))?;
        let local = self
            .vars
            .get(&name(id)?)
            .ok_or_else(|| Error::new(id.span(), "unbound assignment target"))?;
        if local.mutable && op == "+=" && local.ty == Ty::String {
            let part = strings::suffix(self, right)?;
            return Ok(format!("{indent}text_append({}, {part});\n", local.code));
        }
        if !local.mutable || op != "=" && !local.ty.arithmetic() {
            return fail(id, "unsupported assignment target");
        }
        let value = self.expected(right, &local.ty)?;
        Ok(format!("{indent}{} {op} {};\n", local.code, value.code))
    }

    fn assign_element(&self, left: &Expr, right: &Expr, op: &str, indent: &str) -> Result<String> {
        let mut base = left;
        let mut indices = Vec::new();
        while let Expr::Index(index) = base {
            if !index.attrs.is_empty() {
                return fail(index, "attributes on a vector update are unsupported");
            }
            indices.push(&index.index);
            base = &index.expr;
        }
        let id = simple_id(base)
            .ok_or_else(|| Error::new(base.span(), "expected a mutable local vector"))?;
        let local = self
            .vars
            .get(&name(id)?)
            .filter(|local| local.mutable)
            .ok_or_else(|| Error::new(id.span(), "vector updates require a mutable local"))?;
        let mut place = local.code.clone();
        let mut ty = &local.ty;
        for index in indices.into_iter().rev() {
            let Ty::Vec(element) = ty else {
                return fail(index, "indexed assignment requires a vector");
            };
            ty = element;
            let slot = self.expected(index, &Ty::Usize)?;
            place.push_str(&format!("[{}]", slot.code));
        }
        if *ty == Ty::Unknown || op != "=" && !ty.arithmetic() && *ty != Ty::IntLiteral {
            return fail(left, "unsupported vector element assignment");
        }
        // Rust assignment and primitive compound assignment evaluate
        // the right operand before the place. RustV computes indices first.
        let value = self.expected(right, ty)?;
        let tmp = self.fresh();
        Ok(format!(
            "{indent}let {tmp} = {};\n{indent}{place} {op} {tmp};\n",
            value.code
        ))
    }

    fn match_value(&self, m: &syn::ExprMatch) -> Result<Value> {
        let scrutinee = self.expr(&m.expr)?;
        if !matches!(
            scrutinee.ty,
            Ty::Option(_) | Ty::Result(_, _) | Ty::Named(_)
        ) {
            return fail(m, "value-producing match requires variants");
        }
        let mut parts = Vec::new();
        let mut result = None::<Ty>;
        let mut seen = BTreeSet::new();
        for arm in &m.arms {
            if arm.guard.is_some() || !arm.attrs.is_empty() {
                return fail(arm, "guard unsupported in value-producing match");
            }
            let mut scope = self.clone();
            let (pat, kind) = if matches!(arm.pat, Pat::Wild(_)) {
                ("_".into(), "_".into())
            } else {
                scope.variant(&arm.pat, &scrutinee.ty)?
            };
            if seen.contains("_") || !seen.insert(kind) {
                return fail(arm, "unreachable match arm");
            }
            let v = scope.expr(&arm.body)?;
            result = Some(match result {
                None => v.ty,
                Some(t) => t.unify(&v.ty).ok_or_else(|| {
                    Error::new(arm.span(), "match arms return incompatible types")
                })?,
            });
            parts.push(format!("{pat} {{ {} }}", v.code));
        }
        if !matches!(scrutinee.ty, Ty::Named(_)) && !seen.contains("_") && seen.len() != 2 {
            return fail(m, "match must cover both variants");
        }
        Ok(Value {
            ty: result.ok_or_else(|| Error::new(m.span(), "empty match"))?,
            code: format!("match {} {{ {} }}", scrutinee.code, parts.join(" ")),
        })
    }

    fn match_stmt(&self, m: &syn::ExprMatch, indent: &str, tail: Option<&Ty>) -> Result<String> {
        let value = self.expr(&m.expr)?;
        let inner = format!("{indent}    ");
        // Native option, result and enum matches retain their exhaustiveness checks.
        let variant_match = matches!(value.ty, Ty::Named(_) | Ty::Option(_) | Ty::Result(_, _));
        if variant_match && m.arms.iter().all(|a| a.guard.is_none()) {
            let mut out = format!("{indent}match {} {{\n", value.code);
            let mut seen = BTreeSet::new();
            for arm in &m.arms {
                if !arm.attrs.is_empty() {
                    return fail(arm, "unsupported match arm attribute");
                }
                let mut scope = self.clone();
                let (p, kind) = if matches!(&arm.pat, Pat::Wild(_)) {
                    ("_".into(), "_".into())
                } else {
                    scope.variant(&arm.pat, &value.ty)?
                };
                if !seen.insert(kind) {
                    return fail(arm, "duplicate match arm");
                }
                out += &format!(
                    "{inner}{p} {{\n{}{inner}}}\n",
                    scope.arm(&arm.body, &format!("{inner}    "), tail)?
                );
            }
            if matches!(value.ty, Ty::Option(_) | Ty::Result(_, _))
                && !seen.contains("_")
                && seen.len() != 2
            {
                return fail(m, "match must cover both variants");
            }
            return Ok(out + indent + "}\n");
        }
        // A tail match with guards and an unconditional default can be expressed
        // as ordered early returns. Bind the scrutinee once, even if it is a call.
        if tail.is_none()
            || !m
                .arms
                .last()
                .is_some_and(|a| matches!(a.pat, Pat::Wild(_)) && a.guard.is_none())
        {
            return fail(
                m,
                "guarded or literal match requires a returning default arm",
            );
        }
        let val = self.fresh();
        let mut out = format!("{indent}let {val} = {};\n", value.code);
        for (j, arm) in m.arms.iter().enumerate() {
            if !arm.attrs.is_empty() {
                return fail(arm, "unsupported match arm attribute");
            }
            if j + 1 == m.arms.len() {
                out += &self.arm(&arm.body, indent, tail)?;
                break;
            }
            let mut scope = self.clone();
            let condition = if matches!(value.ty, Ty::Option(_) | Ty::Result(_, _) | Ty::Named(_)) {
                let (pat, _) = scope.variant(&arm.pat, &value.ty)?;
                format!("let {pat} = {val}")
            } else {
                let pats = match &arm.pat {
                    Pat::Or(o) if o.attrs.is_empty() => o.cases.iter().collect(),
                    p => vec![p],
                };
                let mut conditions = Vec::new();
                for p in pats {
                    let Pat::Lit(l) = p else {
                        return fail(p, "expected a literal pattern");
                    };
                    let v = self.expr(&Expr::Lit(l.clone()))?;
                    if !(value.ty.accepts(&v.ty) || value.ty.owned_string() && v.ty.owned_string())
                    {
                        return fail(p, "pattern type differs from scrutinee");
                    }
                    conditions.push(format!("({val} == {})", v.code));
                }
                conditions.join(" || ")
            };
            out += &format!("{indent}if {condition} {{\n");
            if let Some((_, guard)) = &arm.guard {
                out += &format!(
                    "{inner}if {} {{\n{}{inner}}}\n",
                    scope.expected(guard, &Ty::Bool)?.code,
                    scope.arm(&arm.body, &format!("{inner}    "), tail)?
                );
            } else {
                out += &scope.arm(&arm.body, &inner, tail)?;
            }
            out += &format!("{indent}}}\n");
        }
        Ok(out)
    }
}
