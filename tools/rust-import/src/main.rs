// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{
    BinOp, Block, Error, Expr, FnArg, Ident, Item, ItemFn, ItemUse, Lit, Pat, ReturnType, Stmt,
    Token, Type, UseTree,
};

type Result<T> = syn::Result<T>;
const USAGE: &str = "Usage: rustv-import [--function NAME ...] INPUT.rs\nWrites the translated RustV source to stdout.";

fn fail<T>(at: impl Spanned, message: &str) -> Result<T> {
    Err(Error::new(at.span(), message))
}

mod bytes;
mod constants;
mod control;
mod imports;
mod iteration;
mod maps;
mod manifest;
mod numeric;
mod pack_toml;
mod paths;
mod project;
mod project_headers;
mod project_syntax;
mod ranges;
mod records;
mod strings;
mod types;
mod vectors;
use imports::Imports;
use std::cell::{Cell, RefCell};
use types::{rust_type, Ty};

fn method<'a>(e: &'a Expr, name: &str, args: usize) -> Option<&'a syn::ExprMethodCall> {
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

fn sdk(b: &Body, module: &str, function: &str, args: &[&str], ty: Ty) -> Value {
    b.module(module);
    Value {
        code: format!("{module}.{function}({})", args.join(", ")),
        ty,
    }
}

// A borrowed result from an owned temporary would dangle in the Rust source.
// Reject that form even though RustV would keep the copied storage alive.
fn borrowed(b: &Body, receiver: &Value, at: impl Spanned, result: Ty) -> Result<Ty> {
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

fn name(id: &Ident) -> Result<String> {
    let s = id.to_string();
    if !s.is_ascii() || !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return fail(id, "raw and non-ASCII identifiers are unsupported");
    }
    // These names have context-sensitive syntax or conflict with operations
    // emitted by the importer.
    const RESERVED: &[&str] = &[
        "await_rust",
        "bool_then_some",
        "option_unwrap_or",
        "option_ok_or",
        "borrow",
        "clamp",
        "err",
        "f32_text",
        "i64_text",
        "int_text",
        "list",
        "list_len",
        "list_first",
        "list_last",
        "list_get",
        "list_pop",
        "list_sort",
        "list_sort_unstable",
        "list_dedup",
        "list_is_sorted",
        "list_contains",
        "list_extend",
        "list_truncate",
        "list_replace",
        "byte_replace",
        "list_insert",
        "list_remove",
        "list_reverse",
        "list_swap",
        "list_swap_remove",
        "list_split_off",
        "map_clear",
        "map_take",
        "map_set",
        "map_get",
        "map_len",
        "map_contains",
        "map_iter_keys",
        "map_iter_values",
        "none",
        "ok",
        "owned",
        "print",
        "push",
        "put",
        "rust_result",
        "sleep",
        "some",
        "sorted_by",
        "set_clear",
        "set_contains",
        "set_difference",
        "set_insert",
        "set_intersection",
        "set_is_disjoint",
        "set_is_subset",
        "set_len",
        "set_remove",
        "set_symmetric_difference",
        "set_union",
        "spawn",
        "sqrt",
        "text_contains",
        "text_append",
        "text_clear",
    ];
    if s.starts_with("rustvimport_") || RESERVED.contains(&s.as_str()) {
        return fail(id, "identifier conflicts with a RustV operation");
    }
    Ok(s)
}

fn parameter_spelling(n: &str) -> String {
    // Module qualifiers and collection constructors share syntax with local names.
    if matches!(
        n,
        "map" | "bytes" | "text" | "fs" | "path" | "encoding" | "env" | "math"
    ) {
        format!("rustvimport_param_{n}")
    } else {
        n.to_owned()
    }
}

struct Signature {
    params: Vec<(String, Ty)>,
    result: Ty,
    mutable: BTreeSet<String>,
}

fn signature(f: &ItemFn, constants: &constants::Constants, imports: &Imports) -> Result<Signature> {
    let s = &f.sig;
    let id = name(&s.ident)?;
    if !f.attrs.iter().all(|a| {
        a.path().is_ident("doc")
            || (a.path().is_ident("inline")
                && (matches!(a.meta, syn::Meta::Path(_))
                    || a.parse_args::<Ident>()
                        .is_ok_and(|mode| mode == "always" || mode == "never")))
    }) {
        return fail(
            f,
            "only documentation and inline hints are supported on functions",
        );
    }
    if s.asyncness.is_some()
        || s.unsafety.is_some()
        || s.constness.is_some()
        || s.abi.is_some()
        || s.variadic.is_some()
        || !s.generics.params.is_empty()
        || s.generics.where_clause.is_some()
    {
        return fail(s, "expected a plain, non-generic Rust function");
    }
    let mut params = Vec::new();
    let mut mutable = BTreeSet::new();
    for argument in &s.inputs {
        let FnArg::Typed(arg) = argument else {
            return fail(argument, "receiver unsupported");
        };
        let Pat::Ident(p) = &*arg.pat else {
            return fail(&arg.pat, "expected a simple parameter name");
        };
        if !arg.attrs.is_empty() || !p.attrs.is_empty() || p.by_ref.is_some() || p.subpat.is_some()
        {
            return fail(argument, "expected an unadorned immutable parameter");
        }
        let n = constants.binding(&p.ident)?;
        if params.iter().any(|(old, _)| old == &n) {
            return fail(argument, "duplicate parameter");
        }
        if p.mutability.is_some() {
            mutable.insert(n.clone());
        }
        params.push((n, rust_type(&arg.ty, imports)?));
    }
    let result = match &s.output {
        ReturnType::Default => Ty::Unit,
        ReturnType::Type(_, ty) => rust_type(ty, imports)?,
    };
    if id == "main" && (!params.is_empty() || result != Ty::Unit) {
        return fail(s, "expected fn main()");
    }
    if result.has_named_ref() {
        return fail(&s.output, "returning a borrowed named type is unsupported");
    }
    if result.has_borrowed_result()
        && params
            .iter()
            .filter(|(_, ty)| ty.has_borrowed_result())
            .count()
            != 1
    {
        return fail(&s.output, "borrowed result requires one borrowed input");
    }
    Ok(Signature {
        params,
        result,
        mutable,
    })
}

#[derive(Clone)]
struct Value {
    code: String,
    ty: Ty,
}

impl Value {
    fn check(self, expected: &Ty, at: &Expr) -> Result<String> {
        if expected.accepts(&self.ty) {
            Ok(self.code)
        } else {
            fail(at, "expression type is outside the expected Rust subset")
        }
    }
}

fn string(lit: &syn::LitStr) -> Result<String> {
    if !lit.suffix().is_empty() {
        return fail(lit, "unsupported string literal suffix");
    }
    // RustV accepts the same escapes used by the Rust string formatter.
    Ok(format!("{:?}", lit.value()))
}

#[derive(Clone)]
struct Local {
    ty: Ty,
    code: String,
    mutable: bool,
}

// Several Rust types expose methods with the same name. During dispatch,
// share the lowering of this call's receiver across those candidate handlers.
// The AST remains live for the enclosing call; only pointer equality is used.
struct Receiver {
    node: *const Expr,
    lowered: Option<Result<Value>>,
}

#[derive(Clone)]
struct Body<'a> {
    signature: &'a Signature,
    functions: &'a BTreeMap<String, Signature>,
    registry: &'a records::Registry,
    constants: &'a constants::Constants,
    modules: &'a RefCell<BTreeSet<String>>,
    used_types: &'a RefCell<Vec<Ty>>,
    next: &'a Cell<usize>,
    receivers: &'a RefCell<Vec<Receiver>>,
    vars: BTreeMap<String, Local>,
    in_loop: bool,
}

impl Body<'_> {
    fn module(&self, name: &str) {
        self.modules.borrow_mut().insert(name.to_string());
    }
    fn fresh(&self) -> String {
        let n = self.next.get();
        self.next.set(n + 1);
        format!("rustvimport_{n}")
    }
    fn expected(&self, e: &Expr, ty: &Ty) -> Result<Value> {
        if let Some(value) = numeric::literal(e, Some(ty)) {
            let value = value?;
            return Ok(Value {
                code: value.check(ty, e)?,
                ty: ty.clone(),
            });
        }
        if matches!(ty, Ty::Map(_, _) | Ty::Set(_)) {
            if let Some(value) = maps::constructor(e, Some(ty), &self.registry.imports) {
                return Ok(Value {
                    code: value?.check(ty, e)?,
                    ty: ty.clone(),
                });
            }
        }
        if let Some(v) = paths::expected(self, e, ty) {
            return v;
        }
        let value = self.expr(e)?;
        if *ty == Ty::Byte && value.ty == Ty::IntLiteral && value.code.parse::<u8>().is_ok() {
            return Ok(Value {
                code: value.code,
                ty: Ty::Byte,
            });
        }
        Ok(Value {
            code: value.check(ty, e)?,
            ty: ty.clone(),
        })
    }
    fn expr(&self, e: &Expr) -> Result<Value> {
        if let Some(cached) = self
            .receivers
            .borrow()
            .last()
            .filter(|f| std::ptr::eq(f.node, e))
            .and_then(|f| f.lowered.clone())
        {
            return cached;
        }
        let is_method = if let Expr::MethodCall(call) = e {
            self.receivers.borrow_mut().push(Receiver {
                node: &*call.receiver,
                lowered: None,
            });
            true
        } else {
            false
        };
        let result = self.inner_expr(e);
        if is_method {
            self.receivers.borrow_mut().pop();
        }
        if let Some(frame) = self
            .receivers
            .borrow_mut()
            .last_mut()
            .filter(|f| std::ptr::eq(f.node, e))
        {
            frame.lowered = Some(result.clone());
        }
        if let Ok(value) = &result {
            self.used_types.borrow_mut().push(value.ty.clone());
        }
        result
    }
    fn inner_expr(&self, e: &Expr) -> Result<Value> {
        if let Some(result) = numeric::expr(self, e) {
            return result;
        }
        if let Expr::Index(i) = e {
            if i.attrs.is_empty() {
                return ranges::index(self, i);
            }
        }
        if let Expr::Reference(r) = e {
            if let Some(result) = ranges::borrowed_slice(self, r) {
                return result;
            }
        }
        if let Some(result) = maps::expr(self, e) {
            return result;
        }
        if let Some(result) = bytes::expr(self, e) {
            return result;
        }
        if let Some(result) = paths::expr(self, e) {
            return result;
        }
        if let Some(result) = strings::expr(self, e) {
            return result;
        }
        if let Some(result) = vectors::expr(self, e) {
            return result;
        }
        if let Some(result) = records::expr(self, e) {
            return result;
        }
        if let Some(result) = self.control_expr(e) {
            return result;
        }
        let (code, ty) = match e {
            Expr::Paren(p) if p.attrs.is_empty() => return self.expr(&p.expr),
            Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
                Lit::Str(s) => (string(s)?, Ty::StaticText),
                Lit::Char(c) if c.suffix().is_empty() => (
                    string(&syn::LitStr::new(&c.value().to_string(), c.span()))?,
                    Ty::Char,
                ),
                Lit::Bool(b) => (b.value.to_string(), Ty::Bool),
                Lit::Int(i) if i.suffix() == "u64" || i.suffix().is_empty() => {
                    let value = i.base10_parse::<u64>()?;
                    // Without Rust's full inference, require the suffix for
                    // values that would overflow a default Rust i32 literal.
                    if i.suffix().is_empty() && value > i32::MAX as u64 {
                        return fail(i, "large integer literal requires an explicit u64 suffix");
                    }
                    (
                        value.to_string(),
                        if i.suffix().is_empty() {
                            Ty::IntLiteral
                        } else {
                            Ty::Int
                        },
                    )
                }
                _ => return fail(l, "unsupported literal"),
            },
            Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() => {
                let Some(id) = p.path.get_ident() else {
                    return fail(p, "unsupported qualified path");
                };
                let n = name(id)?;
                if !self.vars.contains_key(&n) {
                    if let Some(value) = constants::expr(self.constants, id) {
                        return value;
                    }
                }
                let local = self
                    .vars
                    .get(&n)
                    .ok_or_else(|| Error::new(id.span(), "expected a bound variable"))?;
                (local.code.clone(), local.ty.clone())
            }
            Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, syn::UnOp::Not(_)) => {
                let operand = self.expr(&u.expr)?.check(&Ty::Bool, &u.expr)?;
                (format!("!({operand})"), Ty::Bool)
            }
            Expr::Binary(b) if b.attrs.is_empty() => {
                let (left, right) = numeric::operands(self, &b.left, &b.right)?;
                if matches!(&left.ty, Ty::OsStr | Ty::OsString)
                    && matches!(&right.ty, Ty::OsStr | Ty::OsString)
                    && matches!(b.op, BinOp::Eq(_) | BinOp::Ne(_))
                {
                    self.module("fs");
                    let neg = if matches!(b.op, BinOp::Ne(_)) {
                        "!"
                    } else {
                        ""
                    };
                    return Ok(Value {
                        code: format!("{neg}fs.os_equal({}, {})", left.code, right.code),
                        ty: Ty::Bool,
                    });
                }
                let numeric = matches!(
                    left.ty,
                    Ty::IntLiteral | Ty::Int | Ty::Usize | Ty::Byte | Ty::I64 | Ty::F32 | Ty::F64
                ) && (left.ty.accepts(&right.ty) || right.ty.accepts(&left.ty));
                let comparable = left.ty.accepts(&right.ty)
                    || right.ty.accepts(&left.ty)
                    || (left.ty.owned_string() && right.ty.owned_string());
                let (op, result) = match b.op {
                    BinOp::And(_) if left.ty == Ty::Bool && right.ty == Ty::Bool => {
                        ("&&", Ty::Bool)
                    }
                    BinOp::Or(_) if left.ty == Ty::Bool && right.ty == Ty::Bool => ("||", Ty::Bool),
                    BinOp::Eq(_) if comparable && left.ty.comparable() && right.ty.comparable() => {
                        ("==", Ty::Bool)
                    }
                    BinOp::Ne(_) if comparable && left.ty.comparable() && right.ty.comparable() => {
                        ("!=", Ty::Bool)
                    }
                    BinOp::Lt(_) if numeric => ("<", Ty::Bool),
                    BinOp::Le(_) if numeric => ("<=", Ty::Bool),
                    BinOp::Gt(_) if numeric => (">", Ty::Bool),
                    BinOp::Ge(_) if numeric => (">=", Ty::Bool),
                    // u8 arithmetic needs its own overflow semantics. An unconstrained
                    // Rust integer has i32 range and cannot use the native u64 operators.
                    BinOp::Add(_)
                    | BinOp::Sub(_)
                    | BinOp::Mul(_)
                    | BinOp::Div(_)
                    | BinOp::Rem(_)
                        if numeric && (left.ty.arithmetic() || right.ty.arithmetic()) =>
                    {
                        let op = match b.op {
                            BinOp::Add(_) => "+",
                            BinOp::Sub(_) => "-",
                            BinOp::Mul(_) => "*",
                            BinOp::Div(_) => "/",
                            _ => "%",
                        };
                        (
                            op,
                            if left.ty == Ty::IntLiteral {
                                right.ty
                            } else {
                                left.ty
                            },
                        )
                    }
                    _ => return fail(b, "unsupported binary operator or operand types"),
                };
                (format!("({} {op} {})", left.code, right.code), result)
            }
            Expr::MethodCall(m)
                if m.attrs.is_empty()
                    && m.method == "contains"
                    && m.turbofish.is_none()
                    && m.args.len() == 1 =>
            {
                let text = self.expr(&m.receiver)?.check(&Ty::Text, &m.receiver)?;
                let needle = self.expr(&m.args[0])?.check(&Ty::Text, &m.args[0])?;
                (format!("text_contains({text}, {needle})"), Ty::Bool)
            }
            Expr::Call(c) if c.attrs.is_empty() => {
                let Expr::Path(p) = &*c.func else {
                    return fail(&c.func, "expected a function name");
                };
                let Some(id) = p
                    .path
                    .get_ident()
                    .filter(|_| p.qself.is_none() && p.attrs.is_empty())
                else {
                    return fail(p, "unsupported qualified function call");
                };
                let n = name(id)?;
                if self.vars.contains_key(&n) {
                    return fail(id, "callee name is shadowed by a parameter");
                }
                let Some(s) = self.functions.get(&n) else {
                    return fail(id, "callee must be included in the translation");
                };
                if c.args.len() != s.params.len() {
                    return fail(c, "wrong argument count");
                }
                let args = c
                    .args
                    .iter()
                    .zip(&s.params)
                    .map(|(arg, (_, ty))| self.expr(arg)?.check(ty, arg))
                    .collect::<Result<Vec<_>>>()?;
                (format!("{}({})", n, args.join(", ")), s.result.clone())
            }
            _ => return fail(e, "unsupported expression in Rust import"),
        };
        Ok(Value { code, ty })
    }

    fn print(&self, m: &syn::Macro) -> Result<String> {
        if !m.path.is_ident("println") {
            return fail(m, "only println! is supported as a statement");
        }
        let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(m.tokens.clone())?;
        let Some(Expr::Lit(fmt)) = args.first() else {
            return fail(m, "expected a literal format string");
        };
        let Lit::Str(lit) = &fmt.lit else {
            return fail(fmt, "expected a literal format string");
        };
        if !fmt.attrs.is_empty() || !lit.suffix().is_empty() {
            return fail(fmt, "unsupported format literal");
        }
        let value = match args.len() {
            1 if !lit.value().contains(['{', '}']) => string(lit)?,
            2 if lit.value() == "{}" => {
                let v = self.expr(&args[1])?;
                match v.ty {
                    Ty::Bool => format!("if {} {{ \"true\" }} else {{ \"false\" }}", v.code),
                    Ty::Int | Ty::IntLiteral | Ty::Usize | Ty::Byte => {
                        format!("int_text({})", v.code)
                    }
                    Ty::I64 => format!("i64_text({})", v.code),
                    Ty::Text | Ty::StaticText | Ty::String | Ty::Char => v.code,
                    _ => return fail(&args[1], "unsupported println argument type"),
                }
            }
            _ => {
                return fail(
                    m,
                    "supported println! formats are a plain string or \"{}\" and one argument",
                )
            }
        };
        Ok(format!("    print({value});\n"))
    }
}

fn translate(source: &str, selected: &BTreeSet<String>) -> Result<String> {
    let file = syn::parse_file(source)?;
    for attr in &file.attrs {
        if !attr.path().is_ident("doc") {
            return fail(
                attr,
                "crate attributes other than documentation are unsupported",
            );
        }
    }
    let registry = records::Registry::collect(&file)?;
    let constants = constants::collect(&file);
    let mut signatures = BTreeMap::new();
    let mut functions = Vec::new();
    for item in &file.items {
        let Item::Fn(f) = item else {
            if selected.is_empty()
                && !matches!(item, Item::Struct(_) | Item::Enum(_))
                && !matches!(item,Item::Const(c) if constants::supported(c))
                && !matches!(item,Item::Use(u) if imports::supported(u))
            {
                return fail(item, "unsupported item in whole-file import");
            }
            continue;
        };
        let n = f.sig.ident.to_string();
        if selected.is_empty() || selected.contains(&n) {
            if signatures
                .insert(n, signature(f, &constants, &registry.imports)?)
                .is_some()
            {
                return fail(&f.sig.ident, "duplicate function");
            }
            functions.push(f);
        }
    }
    for n in selected {
        if !signatures.contains_key(n) {
            return Err(Error::new(
                proc_macro2::Span::call_site(),
                format!("function {n} not found"),
            ));
        }
    }
    if functions.is_empty() {
        return Err(Error::new(
            proc_macro2::Span::call_site(),
            "no functions to translate",
        ));
    }
    let modules = RefCell::new(BTreeSet::new());
    let used_types = RefCell::new(Vec::new());
    let next = Cell::new(0);
    let receivers = RefCell::new(Vec::new());
    let mut out = String::new();
    for f in functions {
        let n = f.sig.ident.to_string();
        let s = &signatures[&n];
        let params = s
            .params
            .iter()
            .map(|(n, t)| format!("{} {}", t.rv(), parameter_spelling(n)))
            .collect::<Vec<_>>()
            .join(", ");
        let mut body = Body {
            signature: s,
            functions: &signatures,
            registry: &registry,
            constants: &constants,
            modules: &modules,
            used_types: &used_types,
            next: &next,
            receivers: &receivers,
            vars: BTreeMap::new(),
            in_loop: false,
        };
        used_types.borrow_mut().push(s.result.clone());
        let mut prelude = String::new();
        for (param, ty) in &s.params {
            used_types.borrow_mut().push(ty.clone());
            let mutable = s.mutable.contains(param);
            let orig = parameter_spelling(param);
            let code = if mutable {
                let alias = body.fresh();
                prelude.push_str(&format!("    let mut {alias} = {orig};\n"));
                alias
            } else {
                orig
            };
            body.vars.insert(
                param.clone(),
                Local {
                    ty: ty.clone(),
                    code,
                    mutable,
                },
            );
        }
        let mut code = if s.result == Ty::Unit {
            format!("fn {n}({params}) {{\n")
        } else {
            format!("fn {n}({params}) -> {} {{\n", s.result.rv())
        };
        code.push_str(&prelude);
        code.push_str(&body.block(
            &f.block,
            "    ",
            if s.result == Ty::Unit {
                None
            } else {
                Some(&s.result)
            },
        )?);
        code.push_str("}\n");
        if !out.is_empty() {
            out.push('\n')
        }
        out.push_str(&code);
    }
    let mut prefix = String::new();
    for module in modules.into_inner() {
        prefix.push_str(&format!("use std {module};\n"));
    }
    prefix.push_str(&registry.emit_for(&used_types.into_inner(), selected.is_empty())?);
    prefix.push_str(&out);
    Ok(prefix)
}

fn run() -> std::result::Result<(), String> {
    if env::args_os().nth(1).is_some_and(|arg| arg == "--pack-toml") {
        if env::args_os().len() != 2 {
            return Err("--pack-toml reads one manifest from stdin".into());
        }
        return pack_toml::run();
    }
    if env::args_os().nth(1).is_some_and(|arg| arg == "--hash-files") {
        return manifest::hash_files();
    }
    if let Some(mode) = env::args_os()
        .nth(1)
        .filter(|arg| arg == "--manifest" || arg == "--programs")
    {
        let args: Vec<_> = env::args_os().skip(2).collect();
        if let [file] = args.as_slice() {
            return manifest::read(std::path::Path::new(file), mode == "--programs");
        }
        return Err(format!(
            "{} expects one manifest path",
            mode.to_string_lossy()
        ));
    }
    if env::args_os().nth(1).is_some_and(|arg| arg == "--project") {
        return project::run(env::args_os().skip(2).collect());
    }
    let mut input: Option<PathBuf> = None;
    let mut selected = BTreeSet::new();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!("{USAGE}");
            return Ok(());
        } else if arg == "--function" {
            let n = args
                .next()
                .and_then(|n| n.into_string().ok())
                .ok_or("--function requires a function name")?;
            if !selected.insert(n.clone()) {
                return Err(format!("duplicate selection {n}"));
            }
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(format!("unknown option {}\n{USAGE}", arg.to_string_lossy()));
        } else if input.replace(PathBuf::from(arg)).is_some() {
            return Err(USAGE.into());
        }
    }
    let path = input.ok_or(USAGE)?;
    let source = fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    let output = translate(&source, &selected).map_err(|err| {
        let at = err.span().start();
        format!("{}:{}:{}: {err}", path.display(), at.line, at.column + 1)
    })?;
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rustv-import: {message}");
            ExitCode::FAILURE
        }
    }
}
