// SPDX-License-Identifier: GPL-3.0-only
use super::*;

pub(super) struct Slice {
    pub start: Option<String>,
    pub end: Option<String>,
    pub inclusive: bool,
}

impl Slice {
    pub fn parse(b: &Body, r: &syn::ExprRange) -> Result<Self> {
        if !r.attrs.is_empty() {
            return fail(r, "unsupported attribute on slice range");
        }
        let bound = |e: &Expr| b.expected(e, &Ty::Usize).map(|v| v.code);
        Ok(Self {
            start: r.start.as_deref().map(bound).transpose()?,
            end: r.end.as_deref().map(bound).transpose()?,
            inclusive: matches!(r.limits, syn::RangeLimits::Closed(_)),
        })
    }

    pub fn spelling(&self) -> String {
        format!(
            "{}{}{}",
            self.start.as_deref().unwrap_or(""),
            if self.inclusive { "..=" } else { ".." },
            self.end.as_deref().unwrap_or("")
        )
    }
}

pub(super) fn slice_value(
    b: &Body,
    data: &Value,
    range: &syn::ExprRange,
    checked: bool,
) -> Result<Value> {
    let (module, result) = match data.ty {
        Ty::Bytes => ("bytes", Ty::Bytes),
        Ty::StaticText => ("text", Ty::StaticText),
        Ty::Text | Ty::String => ("text", borrowed(b, data, range, Ty::Text)?),
        _ => return fail(range, "expected text or a byte slice"),
    };
    let bounds = Slice::parse(b, range)?;
    if !checked {
        return Ok(Value {
            code: format!("({})[{}]", data.code, bounds.spelling()),
            ty: result,
        });
    }
    let start = bounds.start.as_deref().unwrap_or("0");
    let end = bounds
        .end
        .map_or_else(|| "none()".into(), |v| format!("some({v})"));
    Ok(sdk(
        b,
        module,
        "get_range",
        &[&data.code, start, &end, &bounds.inclusive.to_string()],
        Ty::Option(Box::new(result)),
    ))
}

pub(super) fn borrowed_slice(b: &Body, r: &syn::ExprReference) -> Option<Result<Value>> {
    let Expr::Index(i) = &*r.expr else {
        return None;
    };
    let Expr::Range(range) = &*i.index else {
        return None;
    };
    if !r.attrs.is_empty() || r.mutability.is_some() || !i.attrs.is_empty() {
        return Some(fail(r, "expected an immutable slice"));
    }
    Some(
        b.expr(&i.expr)
            .and_then(|data| slice_value(b, &data, range, false)),
    )
}

pub(super) fn index(b: &Body, i: &syn::ExprIndex) -> Result<Value> {
    let data = b.expr(&i.expr)?;
    let n = b.expected(&i.index, &Ty::Usize)?;
    let ty = match data.ty {
        Ty::Bytes => Ty::Byte,
        Ty::Vec(element) => *element,
        _ => return fail(i, "expected a vector or byte slice"),
    };
    Ok(Value {
        code: format!("({})[{}]", data.code, n.code),
        ty,
    })
}

pub(super) fn integer_loop(b: &Body, e: &Expr) -> Result<(String, Ty)> {
    let Expr::Range(r) = e else {
        return fail(e, "expected a bounded integer range");
    };
    let (Some(start), Some(end)) = (&r.start, &r.end) else {
        return fail(r, "integer loop requires both range bounds");
    };
    if !r.attrs.is_empty() {
        return fail(r, "unsupported attribute on loop range");
    }
    let (start, end) = numeric::operands(b, start, end)?;
    let Some(ty @ (Ty::Int | Ty::Usize | Ty::IntLiteral | Ty::I64)) = start.ty.unify(&end.ty)
    else {
        return fail(r, "expected compatible u64, i64 or usize range bounds");
    };
    let op = if matches!(r.limits, syn::RangeLimits::Closed(_)) {
        "..="
    } else {
        ".."
    };
    Ok((format!("{}{op}{}", start.code, end.code), ty))
}
