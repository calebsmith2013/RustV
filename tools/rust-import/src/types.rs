// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ty {
    Bool,
    Char,
    Int,
    IntLiteral,
    I64,
    F32,
    F64,
    Text,
    StaticText,
    String,
    Unit,
    Bytes,
    Byte,
    ByteRef,
    Usize,
    Path,
    PathBuf,
    OsStr,
    OsString,
    DisplayPath,
    TextPair,
    Vec(Box<Ty>),
    Set(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Named(std::string::String),
    NamedRef(std::string::String),
    Option(Box<Ty>),
    Result(Box<Ty>, Box<Ty>),
    // The uninhabited half of a known constructor, e.g. the success type of Err("...").
    Unknown,
}

impl Ty {
    pub(super) fn rv(&self) -> std::string::String {
        match self {
            Self::Bool => "bool".into(),
            Self::Int | Self::IntLiteral | Self::Byte | Self::ByteRef | Self::Usize => "int".into(),
            Self::I64 => "i64".into(),
            Self::F32 => "f32".into(),
            Self::F64 => "f64".into(),
            Self::Char | Self::Text | Self::StaticText | Self::String => "text".into(),
            Self::Bytes => "bytes".into(),
            Self::Unit => "unit".into(),
            Self::DisplayPath => "text".into(),
            Self::TextPair => "text.SplitPair".into(),
            Self::Vec(t) => format!("list<{}>", t.rv()),
            Self::Set(t) => format!("set<{}>", t.rv()),
            Self::Path | Self::PathBuf | Self::OsStr | Self::OsString => "path".into(),
            Self::Map(k, v) => format!("map<{},{}>", k.rv(), v.rv()),
            Self::Named(n) | Self::NamedRef(n) => n.clone(),
            Self::Option(t) => format!("option<{}>", t.rv()),
            Self::Result(ok, err) => format!("result<{},{}>", ok.rv(), err.rv()),
            Self::Unknown => "unknown".into(),
        }
    }
    pub(super) fn accepts(&self, actual: &Self) -> bool {
        match (self, actual) {
            (_, Self::Unknown) => true,
            (Self::Option(a), Self::Option(b))
            | (Self::Vec(a), Self::Vec(b))
            | (Self::Set(a), Self::Set(b)) => a.accepts(b),
            (Self::Map(a, b), Self::Map(c, d)) => a.accepts(c) && b.accepts(d),
            (Self::Result(a, b), Self::Result(c, d)) => a.accepts(c) && b.accepts(d),
            (Self::Text, Self::StaticText) | (Self::Int | Self::Usize, Self::IntLiteral) => true,
            _ => self == actual,
        }
    }
    pub(super) fn unify(&self, other: &Ty) -> Option<Self> {
        match (self, other) {
            (Self::Unknown, t) | (t, Self::Unknown) => Some(t.clone()),
            (Self::Option(a), Self::Option(b)) => Some(Self::Option(Box::new(a.unify(b)?))),
            (Self::Vec(a), Self::Vec(b)) => Some(Self::Vec(Box::new(a.unify(b)?))),
            (Self::Set(a), Self::Set(b)) => Some(Self::Set(Box::new(a.unify(b)?))),
            (Self::Map(a, b), Self::Map(c, d)) => {
                Some(Self::Map(Box::new(a.unify(c)?), Box::new(b.unify(d)?)))
            }
            (Self::Result(a, b), Self::Result(c, d)) => {
                Some(Self::Result(Box::new(a.unify(c)?), Box::new(b.unify(d)?)))
            }
            (a, b) if a.accepts(b) => Some(a.clone()),
            (a, b) if b.accepts(a) => Some(b.clone()),
            _ => None,
        }
    }
    pub(super) fn has_borrowed_result(&self) -> bool {
        match self {
            Self::NamedRef(_)
            | Self::Text
            | Self::Path
            | Self::OsStr
            | Self::Bytes
            | Self::ByteRef => true,
            Self::Map(a, b) | Self::Result(a, b) => {
                a.has_borrowed_result() || b.has_borrowed_result()
            }
            Self::Option(a) | Self::Vec(a) | Self::Set(a) => a.has_borrowed_result(),
            _ => false,
        }
    }
    pub(super) fn has_named_ref(&self) -> bool {
        match self {
            Self::NamedRef(_) => true,
            Self::Option(t) | Self::Vec(t) | Self::Set(t) => t.has_named_ref(),
            Self::Map(ok, err) | Self::Result(ok, err) => ok.has_named_ref() || err.has_named_ref(),
            _ => false,
        }
    }
    pub(super) fn comparable(&self) -> bool {
        match self {
            Self::Named(_)
            | Self::NamedRef(_)
            | Self::TextPair
            | Self::DisplayPath
            | Self::OsString
            | Self::OsStr => false,
            Self::Option(a) | Self::Vec(a) | Self::Set(a) => a.comparable(),
            Self::Map(a, b) | Self::Result(a, b) => a.comparable() && b.comparable(),
            _ => true,
        }
    }
    pub(super) fn owned_string(&self) -> bool {
        matches!(self, Self::String | Self::Text | Self::StaticText)
    }
    pub(super) fn arithmetic(&self) -> bool {
        matches!(
            self,
            Self::Int | Self::Usize | Self::I64 | Self::F32 | Self::F64
        )
    }
    pub(super) fn copy_scalar(&self) -> bool {
        self.arithmetic()
            || matches!(
                self,
                Self::Bool | Self::Byte | Self::IntLiteral | Self::Char
            )
    }
    pub(super) fn ordered_key(&self) -> bool {
        matches!(
            self,
            Self::Bool
                | Self::Byte
                | Self::Usize
                | Self::Int
                | Self::I64
                | Self::Char
                | Self::String
        )
    }
}

pub(super) fn rust_type(ty: &Type, imports: &Imports) -> Result<Ty> {
    if let Some(result) = bytes::rust_type(ty) {
        return result;
    }
    if let Some(result) = paths::rust_type(ty) {
        return result;
    }
    if let Type::Reference(r) = ty {
        if r.mutability.is_none()
            && matches!(&*r.elem,Type::Path(t) if t.qself.is_none() && t.path.is_ident("str"))
        {
            return match &r.lifetime {
                Some(l) if l.ident == "static" => Ok(Ty::StaticText),
                None => Ok(Ty::Text),
                _ => fail(ty, "named lifetimes are unsupported"),
            };
        }
        if r.lifetime.is_none() && r.mutability.is_none() && matches!(&*r.elem, Type::Path(_)) {
            if let Ok(Ty::Named(n)) = rust_type(&r.elem, imports) {
                return Ok(Ty::NamedRef(n));
            }
        }
    }
    if matches!(ty,Type::Tuple(t) if t.elems.is_empty()) {
        return Ok(Ty::Unit);
    }
    if let Type::Path(t) = ty {
        if t.qself.is_none() {
            let segments = t
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect::<Vec<_>>()
                .join("::");
            if let Some(last) = t.path.segments.last() {
                if let syn::PathArguments::AngleBracketed(args) = &last.arguments {
                    let elem = |n| match args.args.iter().nth(n) {
                        Some(syn::GenericArgument::Type(t)) => rust_type(t, imports).map(Box::new),
                        _ => fail(args, "expected a type argument"),
                    };
                    match segments.as_str() {
                        "Vec" | "std::vec::Vec" if args.args.len() == 1 => {
                            return Ok(Ty::Vec(elem(0)?))
                        }
                        path if args.args.len() == 2
                            && imports.is_btree_map(path, t.path.leading_colon.is_some()) =>
                        {
                            let key = elem(0)?;
                            if !key.ordered_key() {
                                return fail(args, "unsupported ordered map key type");
                            }
                            return Ok(Ty::Map(key, elem(1)?));
                        }
                        path if args.args.len() == 1
                            && imports.is_btree_set(path, t.path.leading_colon.is_some()) =>
                        {
                            let item = elem(0)?;
                            if !item.ordered_key() {
                                return fail(args, "unsupported ordered set element type");
                            }
                            return Ok(Ty::Set(item));
                        }
                        "Option" | "std::option::Option" | "core::option::Option"
                            if args.args.len() == 1 =>
                        {
                            return Ok(Ty::Option(elem(0)?))
                        }
                        "Result" | "std::result::Result" | "core::result::Result"
                            if args.args.len() == 2 =>
                        {
                            return Ok(Ty::Result(elem(0)?, elem(1)?))
                        }
                        _ => (),
                    }
                }
            }
            if let Some(id) = t.path.get_ident() {
                let s = id.to_string();
                return match s.as_str() {
                    "bool" => Ok(Ty::Bool),
                    "char" => Ok(Ty::Char),
                    "u64" => Ok(Ty::Int),
                    "i64" => Ok(Ty::I64),
                    "f32" => Ok(Ty::F32),
                    "f64" => Ok(Ty::F64),
                    "String" => Ok(Ty::String),
                    _ if s.as_bytes()[0].is_ascii_uppercase() => Ok(Ty::Named(name(id)?)),
                    _ => fail(ty, "unsupported Rust type"),
                };
            }
        }
    }
    fail(ty, "unsupported Rust type")
}
