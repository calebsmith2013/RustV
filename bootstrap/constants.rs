// SPDX-License-Identifier: GPL-3.0-only
//! Collect file-scope scalar constants before resolving function bodies. Fold
//! them once for every target, preserving the offsets of all other tokens.

use super::Result;
#[cfg(not(rv_scanner))]
use super::integers::Integer as Width;
use std::collections::BTreeMap;
#[cfg(not(rv_scanner))]
use {super::{parser, spelling}, std::collections::BTreeSet};

#[cfg(rv_scanner)]
#[path = "constant_bridge.rs"]
mod bridge;
#[cfg(rv_scanner)]
pub(super) use bridge::{apply_layouts, array_length, fold, fold_arrays, scalar, with_files};
#[cfg(rv_scanner)]
pub(super) use super::scanner::rv_Constant as Value;
#[cfg(not(rv_scanner))]
use std::sync::Arc;

#[derive(Clone, Default)]
pub(super) struct Source {
    pub words: Vec<String>,
    pub starts: Vec<usize>,
}

#[cfg(not(rv_scanner))]
#[derive(Clone, PartialEq)]
pub(super) enum Value {
    Integer(i128, Width),
    Float(f32),
    Double(f64),
    Bool(bool),
    // The scanner has already canonicalized the quotes and escapes.
    Text(Arc<str>),
}

#[cfg(not(rv_scanner))]
impl Value {
    pub(super) fn ty(&self) -> &'static str {
        match self {
            Self::Integer(_, kind) => kind.name,
            Self::Float(_) => "f32",
            Self::Double(_) => "f64",
            Self::Bool(_) => "bool",
            Self::Text(_) => "text",
        }
    }

    pub(super) fn literal(&self) -> String {
        match self {
            Self::Integer(n, Width::WORD) => n.to_string(),
            Self::Integer(n, kind) => format!("{n}{}", kind.name),
            Self::Float(x) => format!("{x:?}f32"),
            Self::Double(x) => format!("{x:?}f64"),
            Self::Bool(b) => b.to_string(),
            Self::Text(s) => s.to_string(),
        }
    }

    pub(super) fn declaration(&self, name: &str) -> String {
        let ty = match self {
            Self::Text(_) => "&str",
            Self::Integer(_, kind) => kind.host(),
            _ => self.ty(),
        };
        format!("pub const c_{name}: {ty} = {};\n", self.literal())
    }

    pub(super) fn reference(&self, name: &str) -> String {
        if matches!(self, Self::Text(_)) {
            format!("String::from(c_{name})")
        } else {
            format!("c_{name}")
        }
    }

}

#[cfg(not(rv_scanner))]
impl Value {
    fn number(word: &str, negative: bool) -> Result<Self> {
        if super::literals::is_float(word) {
            // Both lexers normalize floats to round-trip decimals with a suffix.
            if let Some(body) = word.strip_suffix("f64") {
                let n = body.parse::<f64>().map_err(|_| "invalid f64 literal")?;
                Ok(Self::Double(if negative { -n } else { n }))
            } else {
                let n = word
                    .trim_end_matches("f32")
                    .parse::<f32>()
                    .map_err(|_| "invalid f32 literal")?;
                Ok(Self::Float(if negative { -n } else { n }))
            }
        } else {
            if negative && !Width::literal(word).signed {
                return Err("a negative integer constant needs an i64 suffix or a narrower signed suffix".into());
            }
            let (n, kind) = parser::integer_value(word, negative)?;
            Ok(Self::Integer(n, kind))
        }
    }

    fn integer(n: Option<i128>, kind: Width, live: bool) -> Result<Self> {
        let n = if live { n } else { Some(0) };
        let (min, max) = kind.bounds();
        match n {
            Some(n) if (min..=max).contains(&n) => Ok(Self::Integer(n, kind)),
            _ => Err(format!("{} overflow in constant expression", kind.name)),
        }
    }

    fn unary(self, op: &str, live: bool) -> Result<Self> {
        match (op, self) {
            ("!", Self::Bool(b)) => Ok(Self::Bool(!b)),
            ("~", Self::Integer(n, kind)) => Ok(Self::Integer(kind.wrap(!n), kind)),
            ("-", Self::Integer(n, kind)) if kind.signed => Self::integer(Some(-n), kind, live),
            ("-", Self::Float(n)) => Ok(Self::Float(-n)),
            ("-", Self::Double(n)) => Ok(Self::Double(-n)),
            (_, value) => Err(format!("cannot apply {op} to a {} constant", value.ty())),
        }
    }

    fn binary(self, op: &str, rhs: Self, live: bool) -> Result<Self> {
        use Value::*;
        let bad = || {
            format!(
                "cannot apply {op} to {} and {} constants",
                self.ty(),
                rhs.ty()
            )
        };
        // The count is always an int. Only the left operand sets the width.
        if matches!(op, "<<" | ">>") {
            let (Integer(a, kind), Integer(b, Width::WORD)) = (&self, &rhs) else {
                return Err(bad());
            };
            let count = *b as u32 % kind.bits;
            let value = if op == ">>" { *a >> count } else { kind.wrap(*a << count) };
            return Ok(Integer(value, *kind));
        }
        if self.ty() != rhs.ty() {
            return Err(bad());
        }
        if matches!(op, "==" | "!=") {
            return Ok(Bool((self == rhs) == (op == "==")));
        }
        macro_rules! numeric {
            ($a:expr, $b:expr, $body:expr) => {
                match op {
                    "<" => Ok(Bool($a < $b)),
                    "<=" => Ok(Bool($a <= $b)),
                    ">" => Ok(Bool($a > $b)),
                    ">=" => Ok(Bool($a >= $b)),
                    _ => $body,
                }
            };
        }
        macro_rules! floating {
            ($a:expr, $b:expr, $kind:ident) => {
                numeric!($a, $b, {
                    let n = match op {
                        "+" => $a + $b,
                        "-" => $a - $b,
                        "*" => $a * $b,
                        "/" => $a / $b,
                        "%" => $a % $b,
                        _ => return Err(bad()),
                    };
                    if live && !n.is_finite() {
                        return Err("non-finite result in constant expression".into());
                    }
                    Ok($kind(if live { n } else { 0.0 }))
                })
            };
        }
        match (&self, &rhs) {
            (Integer(a, kind), Integer(b, _)) => numeric!(a, b, {
                if live && matches!(op, "/" | "%") {
                    if *b == 0 {
                        return Err("division by zero in constant expression".into());
                    }
                    if kind.signed && *a == kind.bounds().0 && *b == -1 {
                        return Err(format!("{} overflow in constant expression", kind.name));
                    }
                }
                let n = match op {
                    "+" => a.checked_add(*b),
                    "-" => a.checked_sub(*b),
                    "*" => a.checked_mul(*b),
                    "/" => a.checked_div(*b),
                    "%" => a.checked_rem(*b),
                    "&" => Some(a & b),
                    "|" => Some(a | b),
                    "^" => Some(a ^ b),
                    _ => return Err(bad()),
                };
                Self::integer(n, *kind, live)
            }),
            (Float(a), Float(b)) => floating!(a, b, Float),
            (Double(a), Double(b)) => floating!(a, b, Double),
            (Bool(a), Bool(b)) if op == "&&" => Ok(Bool(*a && *b)),
            (Bool(a), Bool(b)) if op == "||" => Ok(Bool(*a || *b)),
            _ => Err(bad()),
        }
    }
}

pub(super) type Values = BTreeMap<String, Value>;
// File and token indices are converted to a path, line and column by the driver.
pub(super) type Failure = (usize, usize, String);
type Checked<T> = std::result::Result<T, Failure>;

#[cfg(not(rv_scanner))]
type Edits = Vec<BTreeMap<usize, (usize, usize, String)>>;

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
struct Definition<'a> {
    file: usize,
    start: usize,
    expr: usize,
    end: usize,
    expected: Option<&'a str>,
}

#[cfg(not(rv_scanner))]
struct Resolver<'a> {
    sources: &'a [Source],
    definitions: BTreeMap<&'a str, Definition<'a>>,
    active: BTreeSet<&'a str>,
    values: Values,
}

#[cfg(not(rv_scanner))]
impl<'a> Resolver<'a> {
    fn collect(&mut self, file: usize) -> Checked<()> {
        let words = &self.sources[file].words;
        let mut depth = 0usize;
        let mut i = 0;
        while let Some(word) = words.get(i) {
            match word.as_str() {
                "{" => depth += 1,
                "}" => depth = depth.saturating_sub(1),
                "const" if depth == 0 && (i == 0 || matches!(words[i - 1].as_str(), ";" | "}")) => {
                    let start = i;
                    i += 1;
                    let get = |at| words.get(at).map(String::as_str).unwrap_or("");
                    let name = get(i);
                    if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                        || matches!(
                            name,
                            "_" | "true"
                                | "false"
                                | "if"
                                | "else"
                                | "match"
                                | "fn"
                                | "let"
                                | "mut"
                                | "struct"
                                | "enum"
                                | "const"
                                | "return"
                                | "use"
                                | "for"
                                | "while"
                                | "break"
                                | "continue"
                                | "spawn"
                        )
                    {
                        return Err((file, i, "expected a constant name".into()));
                    }
                    if self.definitions.contains_key(name) {
                        return Err((file, i, format!("duplicate constant {name}")));
                    }
                    i += 1;
                    let mut expected = None;
                    if get(i) == ":" {
                        i += 1;
                        let ty = get(i);
                        if Width::named(ty).is_none() && !matches!(ty, "bool" | "f32" | "f64" | "text") {
                            return Err((
                                file,
                                i,
                                "constant type must be int, i64, f32, f64, bool or text, or a fixed-width integer".into(),
                            ));
                        }
                        expected = Some(ty);
                        i += 1;
                    }
                    if get(i) != "=" {
                        return Err((file, i, format!("expected = after constant {name}")));
                    }
                    i += 1;
                    let expr = i;
                    while i < words.len() && !matches!(get(i), ";" | "{" | "}") {
                        i += 1;
                    }
                    if get(i) != ";" {
                        return Err((file, i, format!("expected ; after constant {name}")));
                    }
                    self.definitions.insert(
                        name,
                        Definition {
                            file,
                            start,
                            expr,
                            end: i,
                            expected,
                        },
                    );
                }
                _ => {}
            }
            i += 1;
        }
        Ok(())
    }

    fn value(&mut self, name: &'a str, file: usize, pos: usize, depth: usize) -> Checked<Value> {
        if let Some(value) = self.values.get(name) {
            return Ok(value.clone());
        }
        let Some(def) = self.definitions.get(name).copied() else {
            let error = spelling::unknown("constant", name, self.definitions.keys().copied());
            return Err((file, pos, error));
        };
        if !self.active.insert(name) {
            return Err((file, pos, format!("cyclic definition of constant {name}")));
        }
        let mut cursor = def.expr;
        let value = self.expression(def.file, &mut cursor, 1, depth + 1, true)?;
        if cursor != def.end {
            return Err((
                def.file,
                cursor,
                format!("unexpected token in constant {name}"),
            ));
        }
        if let Some(ty) = def.expected {
            if ty != value.ty() {
                return Err((
                    def.file,
                    def.expr,
                    format!("constant {name} expects {ty}, got {}", value.ty()),
                ));
            }
        }
        self.active.remove(name);
        self.values.insert(name.to_owned(), value.clone());
        Ok(value)
    }

    fn expression(
        &mut self,
        file: usize,
        cursor: &mut usize,
        min: u8,
        depth: usize,
        live: bool,
    ) -> Checked<Value> {
        let words = &self.sources[file].words;
        let pos = *cursor;
        if depth > 64 {
            return Err((
                file,
                pos,
                "constant expression nesting exceeds 64 levels".into(),
            ));
        }
        let word = words.get(pos).map(String::as_str).unwrap_or("");
        *cursor += 1;
        let fail = |message: String| (file, pos, message);
        let number = |word: &str| word.starts_with(|ch: char| ch.is_ascii_digit());
        let mut lhs = match word {
            "(" => {
                let result = self.expression(file, cursor, 1, depth + 1, live)?;
                if !words.get(*cursor).is_some_and(|s| s == ")") {
                    return Err((file, *cursor, "expected ) in constant expression".into()));
                }
                *cursor += 1;
                result
            }
            "-" if words.get(*cursor).is_some_and(|s| number(s)) => {
                *cursor += 1;
                Value::number(&words[*cursor - 1], true).map_err(fail)?
            }
            "!" | "~" | "-" => self
                .expression(file, cursor, 10, depth + 1, live)?
                .unary(word, live)
                .map_err(fail)?,
            "true" | "false" => Value::Bool(word == "true"),
            _ if number(word) => Value::number(word, false).map_err(fail)?,
            _ if word.starts_with('"') => Value::Text(word.into()),
            _ if word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') => {
                if words.get(*cursor).is_some_and(|s| s == "." || s == "(") {
                    return Err(fail("constant expressions cannot call functions".into()));
                }
                self.value(word, file, pos, depth)?
            }
            _ => return Err(fail("expected a scalar literal or constant name".into())),
        };
        while let Some(op) = parser::binary_operator(&words[*cursor..]) {
            let level = parser::precedence(op);
            if level < min {
                break;
            }
            let at = *cursor;
            *cursor += if matches!(op, "<<" | ">>" | ">=") {
                2
            } else {
                1
            };
            // A skipped branch must still have the right types and names.
            let run = live
                && !matches!(
                    (&lhs, op),
                    (Value::Bool(false), "&&") | (Value::Bool(true), "||")
                );
            let rhs = self.expression(file, cursor, level + 1, depth + 1, run)?;
            lhs = lhs
                .binary(op, rhs, live)
                .map_err(|message| (file, at, message))?;
        }
        Ok(lhs)
    }
}

#[cfg(not(rv_scanner))]
fn resolve(sources: &mut [Source]) -> Checked<(Values, Edits)> {
    let mut resolver = Resolver {
        sources,
        definitions: BTreeMap::new(),
        active: BTreeSet::new(),
        values: Values::new(),
    };
    for file in 0..sources.len() {
        resolver.collect(file)?;
    }
    if resolver.definitions.is_empty() {
        return Ok((Values::new(), Vec::new()));
    }
    let mut folded = vec![BTreeMap::new(); sources.len()];
    for (name, def) in resolver.definitions.clone() {
        let value = resolver.value(name, def.file, def.start + 1, 0)?;
        folded[def.file].insert(def.start, (def.expr, def.end, value.literal()));
    }
    Ok((resolver.values, folded))
}

// Replace each declaration with a compact marker, name and canonical literal.
// The interpreter can then read forward references and pattern bounds without
// evaluating a second implementation of this expression language.
#[cfg(not(rv_scanner))]
pub(super) fn fold(sources: &mut [Source]) -> Checked<Values> {
    let (values, folded) = resolve(sources)?;
    for (source, mut changes) in sources.iter_mut().zip(folded) {
        if changes.is_empty() {
            continue;
        }
        let Source { words, starts } = std::mem::take(source);
        let mut iter = words.into_iter().enumerate();
        while let Some((i, word)) = iter.next() {
            if let Some((expr, end, literal)) = changes.remove(&i) {
                let name = iter.next().unwrap().1;
                source.words.extend(["@constant".into(), name, literal]);
                source
                    .starts
                    .extend([starts[i], starts[i + 1], starts[expr]]);
                iter.nth(end - i - 2);
            } else {
                source.words.push(word);
                source.starts.push(starts[i]);
            }
        }
    }
    Ok(values)
}

// The same scalar evaluator handles array type arguments and repetitions.
// Bound the input so a closing > is never parsed as a comparison or shift.
#[cfg(not(rv_scanner))]
pub(super) fn scalar(words: &[String], values: &Values) -> Result<Value> {
    let source = Source { words: words.to_vec(), starts: vec![] };
    let mut resolver = Resolver {
        sources: std::slice::from_ref(&source),
        definitions: BTreeMap::new(),
        active: BTreeSet::new(),
        values: words.iter().filter_map(|name|
            values.get(name).map(|value| (name.clone(), value.clone()))).collect(),
    };
    let mut cursor = 0;
    let value = resolver.expression(0, &mut cursor, 1, 0, true).map_err(|(_, _, reason)| reason)?;
    if cursor != words.len() { return Err("expected a constant expression".into()); }
    Ok(value)
}

#[cfg(not(rv_scanner))]
pub(super) fn array_length(words: &[String], values: &Values) -> Result<usize> {
    let prefix = "an array length must be a constant int";
    let value = scalar(words, values).map_err(|reason| format!("{prefix} ({reason})"))?;
    let Value::Integer(n, Width::WORD) = value else { return Err(prefix.into()) };
    // Keep dimensions portable across 32- and 64-bit targets.
    u32::try_from(n).map(|n| n as usize).map_err(|_| "array length exceeds 4294967295".into())
}

#[cfg(not(rv_scanner))]
fn array_lengths(words: &mut Vec<String>) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut stack = Vec::new();
    let (mut parens, mut level) = (0usize, 0);
    let (mut begin, mut fixed) = (0, false);
    for (i, word) in words.iter().enumerate() {
        match word.as_str() {
            "(" => parens += 1,
            ")" => parens = parens.saturating_sub(1),
            "<" if i > 0 && words[i - 1] == "array" => {
                stack.push((begin, level, fixed));
                (begin, level, fixed) = (0, parens, true);
            }
            _ if stack.is_empty() || level != parens => (),
            "<" => {
                stack.push((begin, level, fixed));
                (begin, fixed) = (0, false);
            }
            "," if fixed && begin == 0 => begin = i + 1,
            ">" if words[i-1] != "-" => {
                if fixed && begin > 0 { ranges.push((begin, i)); }
                (begin, level, fixed) = stack.pop().unwrap();
            }
            _ => (),
        }
    }
    ranges
}

#[cfg(not(rv_scanner))]
pub(super) fn fold_arrays(sources: &mut [Source]) -> Checked<Values> {
    let values = fold(sources)?;
    let params = super::lengths::Index::read(sources)?;
    for (file, source) in sources.iter_mut().enumerate() {
        let ranges = array_lengths(&mut source.words);
        let mut lengths = BTreeMap::new();
        params.arguments(file, &mut source.words, &values, &mut lengths)?;
        if ranges.is_empty() && lengths.is_empty() { continue; }
        let mut last = 0;
        for (start, end) in ranges {
            if start < last { return Err((file, start, "overlapping array lengths".into())); }
            let size = params.resolve(file, start, &source.words[start..end], &values, false)?;
            lengths.insert(start, (end, size));
            last = end;
        }
        let Source { words, starts } = std::mem::take(source);
        let mut iter = words.into_iter().enumerate();
        while let Some((i, word)) = iter.next() {
            if let Some((end, size)) = lengths.remove(&i) {
                source.words.push(size);
                if end > i + 1 { iter.nth(end - i - 2); }
            } else {
                source.words.push(word);
            }
            source.starts.push(starts[i]);
        }
    }
    Ok(values)
}
