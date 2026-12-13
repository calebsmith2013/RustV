// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[derive(Default)]
pub(super) struct Constants {
    items: BTreeMap<String, Vec<syn::ItemConst>>,
    value_names: BTreeSet<String>,
    glob_import: bool,
}

impl Constants {
    fn imports(&mut self, tree: &syn::UseTree, parent: Option<&Ident>) {
        use syn::UseTree;
        match tree {
            UseTree::Path(p) => self.imports(&p.tree, Some(&p.ident)),
            UseTree::Group(g) => g.items.iter().for_each(|t| self.imports(t, parent)),
            UseTree::Glob(_) => self.glob_import = true,
            UseTree::Name(n) => {
                let id = if n.ident == "self" {
                    parent.unwrap_or(&n.ident)
                } else {
                    &n.ident
                };
                self.value_names.insert(id.to_string());
            }
            UseTree::Rename(r) => {
                self.value_names.insert(r.rename.to_string());
            }
        }
    }

    pub(super) fn shadows(&self, id: &Ident) -> bool {
        self.value_names.contains(&id.to_string())
    }

    pub(super) fn prelude_name(&self, id: &Ident) -> bool {
        !self.glob_import && !self.shadows(id)
    }

    pub(super) fn binding(&self, id: &Ident) -> Result<String> {
        let n = name(id)?;
        if self.shadows(id) || matches!(n.as_str(), "Some" | "None" | "Ok" | "Err") {
            return fail(
                id,
                "constant, imported name or constructor in binding position is unsupported",
            );
        }
        Ok(n)
    }

    // An unqualified identifier in a refutable pattern might be a constant or
    // unit variant supplied by a glob. Resolving that requires its module.
    pub(super) fn payload_binding(&self, id: &Ident) -> Result<String> {
        if self.glob_import {
            return fail(
                id,
                "cannot resolve a payload binding with a wildcard import",
            );
        }
        self.binding(id)
    }
}

pub(super) fn collect(file: &syn::File) -> Constants {
    let mut constants = Constants::default();
    for item in &file.items {
        match item {
            Item::Const(c) => {
                constants.value_names.insert(c.ident.to_string());
                constants
                    .items
                    .entry(c.ident.to_string())
                    .or_default()
                    .push(c.clone());
            }
            Item::Static(s) => {
                constants.value_names.insert(s.ident.to_string());
            }
            Item::Struct(s) if matches!(s.fields, syn::Fields::Unit | syn::Fields::Unnamed(_)) => {
                constants.value_names.insert(s.ident.to_string());
            }
            Item::Fn(f)
                if matches!(
                    f.sig.ident.to_string().as_str(),
                    "Some" | "None" | "Ok" | "Err"
                ) =>
            {
                constants.value_names.insert(f.sig.ident.to_string());
            }
            // The importer builds ordinary functions with the test harness disabled.
            Item::Use(u)
                if !u.attrs.iter().any(|a| {
                    a.path().is_ident("cfg") && a.parse_args::<Ident>().is_ok_and(|id| id == "test")
                }) =>
            {
                constants.imports(&u.tree, None)
            }
            _ => (),
        }
    }
    constants
}

fn value(item: &syn::ItemConst) -> Result<Value> {
    if !item.attrs.iter().all(|a| a.path().is_ident("doc"))
        || !item.generics.params.is_empty()
        || item.generics.where_clause.is_some()
    {
        return fail(item, "unsupported constant declaration");
    }
    if let Type::Path(ty) = &*item.ty {
        let kind = match path_name(&ty.path).as_str() {
            "f32" => Ty::F32,
            "f64" => Ty::F64,
            "i64" => Ty::I64,
            _ => return fail(&item.ty, "expected a supported scalar or string constant"),
        };
        let Some(value) = numeric::literal(&item.expr, Some(&kind)) else {
            return fail(&item.expr, "expected a numeric literal constant");
        };
        let code = value?.check(&kind, &item.expr)?;
        return Ok(Value { code, ty: kind });
    }
    // A borrowed string literal in a constant has static storage.
    let Type::Reference(r) = &*item.ty else {
        return fail(&item.ty, "expected a string constant");
    };
    if r.mutability.is_some()
        || r.lifetime.as_ref().is_some_and(|l| l.ident != "static")
        || !matches!(&*r.elem,Type::Path(t) if t.qself.is_none() && t.path.is_ident("str"))
    {
        return fail(&item.ty, "expected a string constant");
    }
    let Expr::Lit(l) = &*item.expr else {
        return fail(&item.expr, "expected a string literal constant");
    };
    let Lit::Str(s) = &l.lit else {
        return fail(l, "expected a string literal");
    };
    if !l.attrs.is_empty() {
        return fail(l, "unsupported constant initializer attribute");
    }
    Ok(Value {
        code: string(s)?,
        ty: Ty::StaticText,
    })
}

pub(super) fn supported(item: &syn::ItemConst) -> bool {
    value(item).is_ok()
}

pub(super) fn expr(constants: &Constants, id: &Ident) -> Option<Result<Value>> {
    constants
        .items
        .get(&id.to_string())
        .map(|items| match items.as_slice() {
            [item] => value(item),
            _ => fail(id, "ambiguous constant definition"),
        })
}
