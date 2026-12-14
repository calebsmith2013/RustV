// SPDX-License-Identifier: GPL-3.0-only
//! Preserve the precision of Rust scalars. In particular an unsuffixed
//! float in Rust can inherit the width of its other operand. RustV would
//! otherwise interpret the same spelling as an f32.
use super::*;

fn number(code: String, ty: Ty) -> Value {
    Value { code, ty }
}

fn parens(mut e: &Expr) -> &Expr {
    while let Expr::Paren(p) = e {
        if !p.attrs.is_empty() {
            break;
        }
        e = &p.expr;
    }
    e
}

fn magnitude(e: &Expr) -> (&Expr, bool) {
    match parens(e) {
        Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, syn::UnOp::Neg(_)) => {
            (parens(&u.expr), true)
        }
        expression => (expression, false),
    }
}

// Preserve the width even for integral floats, negative zero and values
// close to a rounding midpoint. Never parse via an intermediate f64.
fn float(src: &str, ty: Ty, sign: &str, at: &Expr) -> Result<Value> {
    let code = match ty {
        Ty::F32 => src
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| format!("{sign}{v:?}f32")),
        Ty::F64 => src
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| format!("{sign}{v:?}f64")),
        _ => None,
    };
    match code {
        Some(code) => Ok(number(code, ty)),
        None => fail(
            at,
            "expected a finite floating-point literal of the selected precision",
        ),
    }
}

fn named(path: &syn::Path, negative: bool) -> Option<Value> {
    let spelling = path_name(path);
    let key = spelling
        .strip_prefix("std::")
        .or_else(|| spelling.strip_prefix("core::"))
        .unwrap_or(&spelling);
    let sign = if negative { "-" } else { "" };
    if !negative {
        match key {
            "i64::MIN" => return Some(number(format!("{}i64", i64::MIN), Ty::I64)),
            "i64::MAX" => return Some(number(format!("{}i64", i64::MAX), Ty::I64)),
            _ => (),
        }
    }
    macro_rules! constant {
        ($width:ident,$ty:ident,$name:expr) => {{
            use std::$width::consts;
            let value = match $name {
                "PI" => consts::PI,
                "TAU" => consts::TAU,
                "LN_2" => consts::LN_2,
                "LN_10" => consts::LN_10,
                "FRAC_PI_2" => consts::FRAC_PI_2,
                "FRAC_PI_4" => consts::FRAC_PI_4,
                "SQRT_2" => consts::SQRT_2,
                "E" => consts::E,
                _ => return None,
            };
            Some(number(
                format!("{sign}{value:?}{}", stringify!($width)),
                Ty::$ty,
            ))
        }};
    }
    match key.split_once("::consts::") {
        Some(("f32", name)) => constant!(f32, F32, name),
        Some(("f64", name)) => constant!(f64, F64, name),
        _ => None,
    }
}

pub(super) fn literal(e: &Expr, expected: Option<&Ty>) -> Option<Result<Value>> {
    let (expr, negative) = magnitude(e);
    let sign = if negative { "-" } else { "" };
    if let Expr::Path(p) = expr {
        if p.attrs.is_empty() && p.qself.is_none() && p.path.segments.len() > 1 {
            return named(&p.path, negative).map(Ok);
        }
    }
    let Expr::Lit(l) = expr else { return None };
    if !l.attrs.is_empty() {
        return None;
    }
    match &l.lit {
        Lit::Int(i)
            if i.suffix() == "i64" || (i.suffix().is_empty() && expected == Some(&Ty::I64)) =>
        {
            // Parse the signed spelling together to admit i64::MIN.
            Some(
                match format!("{sign}{}", i.base10_digits()).parse::<i64>() {
                    Ok(n) => Ok(number(format!("{n}i64"), Ty::I64)),
                    Err(_) => fail(e, "integer literal exceeds i64 range"),
                },
            )
        }
        Lit::Int(i) if matches!(i.suffix(), "f32" | "f64") => {
            let ty = if i.suffix() == "f32" {
                Ty::F32
            } else {
                Ty::F64
            };
            Some(float(i.base10_digits(), ty, sign, e))
        }
        Lit::Float(v) => {
            let ty = match v.suffix() {
                "f32" => Ty::F32,
                "f64" => Ty::F64,
                "" if expected == Some(&Ty::F32) => Ty::F32,
                "" => Ty::F64,
                _ => return None,
            };
            Some(float(v.base10_digits(), ty, sign, e))
        }
        _ => None,
    }
}

fn inferred(e: &Expr) -> bool {
    let Expr::Lit(l) = magnitude(e).0 else {
        return false;
    };
    match &l.lit {
        Lit::Int(i) => i.suffix().is_empty(),
        Lit::Float(f) => f.suffix().is_empty(),
        _ => false,
    }
}

pub(super) fn operands(body: &Body, a: &Expr, b: &Expr) -> Result<(Value, Value)> {
    // Examine a typed operand first only if no other operation could run
    // in the literal. The emitted operands stay in their original order.
    let operand = |e: &Expr, other: &Ty| literal(e, Some(other)).unwrap_or_else(|| body.expr(e));
    if inferred(a) && !inferred(b) {
        let right = body.expr(b)?;
        Ok((operand(a, &right.ty)?, right))
    } else {
        let left = body.expr(a)?;
        let right = operand(b, &left.ty)?;
        Ok((left, right))
    }
}

fn cast(body: &Body, c: &syn::ExprCast) -> Result<Value> {
    use Ty::*;
    let target = rust_type(&c.ty, &body.registry.imports)?;
    let source = body.expr(&c.expr)?;
    let name = match (&source.ty, &target) {
        (Int | IntLiteral | Usize | Byte, Int | Usize)
        | (I64, I64)
        | (F32, F32)
        | (F64, F64)
        | (Byte, Byte) => return Ok(number(source.code, target)),
        (Int | IntLiteral | Usize | Byte, I64) => "i64_from_bits",
        (I64, Int | Usize) => "i64_bits",
        (Int | IntLiteral | Usize | Byte, F32) => "from_int",
        (Int | IntLiteral | Usize | Byte, F64) => "real",
        (I64, F32) => "from_i64",
        (I64, F64) => "real_i64",
        (F32, F64) => "widen",
        (F64, F32) => "narrow",
        (F32, Int | Usize) => "saturating_int",
        (F64, Int | Usize) => "saturating_int64",
        (F32, I64) => "saturating_i64",
        (F64, I64) => "trunc_i64",
        _ => return fail(c, "unsupported conversion between Rust numeric types"),
    };
    Ok(sdk(body, "math", name, &[&source.code], target))
}

fn method(body: &Body, m: &syn::ExprMethodCall) -> Option<Result<Value>> {
    use Ty::*;
    let name = m.method.to_string();
    let n = m.args.len();
    if !matches!(
        name.as_str(),
        "abs"
            | "sqrt"
            | "exp"
            | "exp_m1"
            | "ln"
            | "ln_1p"
            | "log2"
            | "log10"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "sinh"
            | "floor"
            | "round"
            | "ceil"
            | "hypot"
            | "atan2"
            | "rem_euclid"
            | "powf"
            | "is_finite"
            | "is_nan"
            | "is_infinite"
            | "signum"
            | "to_degrees"
            | "to_radians"
            | "min"
            | "max"
            | "clamp"
            | "unsigned_abs"
            | "isqrt"
            | "checked_add"
            | "checked_sub"
            | "checked_mul"
            | "checked_div"
            | "checked_rem"
            | "checked_div_euclid"
            | "checked_rem_euclid"
            | "wrapping_add"
            | "wrapping_sub"
            | "wrapping_mul"
    ) {
        return None;
    }
    let receiver = body.expr(&m.receiver).ok()?;
    let ty = &receiver.ty;
    let checked = || Option(Box::new(ty.clone()));
    let (function, result) = match (ty, name.as_str(), n) {
        (I64, "unsigned_abs", 0) => ("magnitude", Int),
        (Int | Usize, "isqrt", 0) => ("isqrt", ty.clone()),
        (I64, "checked_add", 1) => ("add_i64", checked()),
        (I64, "checked_sub", 1) => ("sub_i64", checked()),
        (I64, "checked_mul", 1) => ("mul_i64", checked()),
        (I64, "checked_div", 1) => ("div_i64", checked()),
        (I64, "checked_rem", 1) => ("rem_i64", checked()),
        (I64, "checked_div_euclid", 1) => ("div_euclid_i64", checked()),
        (I64, "checked_rem_euclid", 1) => ("rem_euclid_i64", checked()),
        (Int | Usize, "checked_add" | "checked_sub" | "checked_mul", 1) => {
            (name.as_str(), checked())
        }
        (Int | Usize, "wrapping_add" | "wrapping_sub" | "wrapping_mul", 1) => {
            (name.as_str(), ty.clone())
        }
        (F32, "sqrt", 0) => ("sqrt", F32),
        (F32, "clamp", 2) => ("clamp", F32),
        (
            F32,
            "abs" | "exp" | "exp_m1" | "ln" | "ln_1p" | "log2" | "log10" | "floor" | "round"
            | "ceil" | "sin" | "cos" | "tan" | "asin" | "acos" | "signum",
            0,
        )
        | (F32, "min" | "max" | "atan2" | "hypot" | "rem_euclid", 1) => (name.as_str(), F32),
        (F32, "is_finite", 0) => ("finite", Bool),
        (F32, "is_nan", 0) => ("is_nan", Bool),
        (F32, "is_infinite", 0) => ("is_infinite", Bool),
        (F32, "to_radians", 0) => ("radians", F32),
        (F32, "to_degrees", 0) => ("degrees", F32),
        (F32, "powf", 1) => ("pow", F32),
        (F64, "abs", 0) => ("abs64", F64),
        (F64, "sqrt", 0) => ("sqrt64", F64),
        (F64, "exp", 0) => ("exp64", F64),
        (F64, "exp_m1", 0) => ("exp_m1_64", F64),
        (F64, "ln", 0) => ("ln64", F64),
        (F64, "ln_1p", 0) => ("ln_1p64", F64),
        (F64, "log2", 0) => ("log2_64", F64),
        (F64, "log10", 0) => ("log10_64", F64),
        (F64, "sin", 0) => ("sin64", F64),
        (F64, "cos", 0) => ("cos64", F64),
        (F64, "asin", 0) => ("asin64", F64),
        (F64, "acos", 0) => ("acos64", F64),
        (F64, "tan", 0) => ("tan64", F64),
        (F64, "sinh", 0) => ("sinh64", F64),
        (F64, "floor", 0) => ("floor64", F64),
        (F64, "round", 0) => ("round64", F64),
        (F64, "ceil", 0) => ("ceil64", F64),
        (F64, "is_finite", 0) => ("finite64", Bool),
        (F64, "is_nan", 0) => ("is_nan64", Bool),
        (F64, "is_infinite", 0) => ("is_infinite64", Bool),
        (F64, "to_radians", 0) => ("radians64", F64),
        (F64, "to_degrees", 0) => ("degrees64", F64),
        (F64, "powf", 1) => ("pow64", F64),
        (F64, "atan2", 1) => ("atan2_64", F64),
        (F64, "hypot", 1) => ("hypot64", F64),
        (F64, "rem_euclid", 1) => ("rem_euclid64", F64),
        (F64, "min", 1) => ("min64", F64),
        (F64, "max", 1) => ("max64", F64),
        (F64, "clamp", 2) => ("clamp64", F64),
        _ => return None,
    };
    Some((|| {
        let mut args = vec![receiver.code];
        for arg in &m.args {
            args.push(body.expected(arg, ty)?.code);
        }
        if !matches!(function, "clamp" | "sqrt") {
            body.module("math");
        }
        let prefix = if matches!(function, "clamp" | "sqrt") {
            ""
        } else {
            "math."
        };
        Ok(number(
            format!("{prefix}{function}({})", args.join(", ")),
            result,
        ))
    })())
}

pub(super) fn expr(body: &Body, e: &Expr) -> Option<Result<Value>> {
    if let Some(value) = literal(e, None) {
        return Some(value);
    }
    match e {
        Expr::Cast(c) if c.attrs.is_empty() => Some(cast(body, c)),
        Expr::MethodCall(m) if m.attrs.is_empty() && m.turbofish.is_none() => method(body, m),
        Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, syn::UnOp::Neg(_)) => Some((|| {
            let value = body.expr(&u.expr)?;
            if !matches!(value.ty, Ty::I64 | Ty::F32 | Ty::F64) {
                return fail(e, "negation needs a signed or floating-point value");
            }
            Ok(number(format!("-({})", value.code), value.ty))
        })(
        )),
        _ => None,
    }
}
