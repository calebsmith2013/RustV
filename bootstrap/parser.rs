use super::Result;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
enum Binding {
    Immutable,
    Mutable,
}

#[derive(Clone, Default)]
struct Scope {
    bindings: HashMap<String, Binding>,
    in_loop: bool,
}

pub(super) struct Tokens {
    all: std::sync::Arc<Vec<String>>,
    pos: usize,
}

impl From<Vec<String>> for Tokens {
    fn from(words: Vec<String>) -> Self {
        Self {
            all: std::sync::Arc::new(words),
            pos: 0,
        }
    }
}

impl Tokens {
    fn as_slice(&self) -> &[String] {
        &self.all[self.pos..]
    }
    pub(super) fn len(&self) -> usize {
        self.all.len() - self.pos
    }
}

pub(super) struct Parser {
    pub(super) spawned: bool,
    pub(super) exports: Vec<String>,
    pub(super) standard: HashSet<String>,
    pub(super) external: HashSet<String>,
    pub(super) words: Tokens,
}

impl Parser {
    fn take(&mut self) -> Result<String> {
        let word = self
            .words
            .as_slice()
            .first()
            .ok_or("unexpected end of file")?
            .clone();
        self.words.pos += 1;
        Ok(word)
    }
    pub(super) fn at(&self, word: &str) -> bool {
        self.words.as_slice().first().is_some_and(|s| s == word)
    }
    pub(super) fn expect(&mut self, word: &str) -> Result<()> {
        let got = self.take()?;
        if got == word {
            Ok(())
        } else {
            Err(format!("expected {word}, got {got}"))
        }
    }
    pub(super) fn name(&mut self) -> Result<String> {
        let name = self.take()?;
        if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            Ok(name)
        } else {
            Err(format!("expected identifier, got {name}"))
        }
    }
    fn qualified(&mut self, first: String) -> Result<String> {
        if self.external.contains(&first) && self.at(".") {
            let mut path = format!("::{first}");
            while self.at(".") {
                self.take()?;
                path.push_str("::");
                path.push_str(&self.name()?);
            }
            Ok(path)
        } else if self.standard.contains(&first) && self.at(".") {
            self.take()?;
            let item = self.name()?;
            if matches!(first.as_str(), "audio" | "parquet") {
                Ok(format!("rustv_{first}::rv_{item}"))
            } else {
                Ok(format!("rustv_modules::{first}::rv_{item}"))
            }
        } else if first == "lantern" && self.at(".") {
            self.take()?;
            Ok(format!("lantern::rv_{}", self.name()?))
        } else {
            Ok(format!("rv_{first}"))
        }
    }

    fn map_types(&mut self) -> Result<(String, String)> {
        self.expect("<")?;
        let key = self.ty()?;
        self.expect(",")?;
        let value = self.ty()?;
        self.expect(">")?;
        Ok((key, value))
    }

    #[cfg(rv_scanner)]
    fn ty(&mut self) -> Result<String> {
        let (next, result) = super::scanner::parse_type(
            self.words.all.clone(),
            self.words.pos,
            &self.standard,
            &self.external,
        );
        self.words.pos = next;
        result
    }

    #[cfg(not(rv_scanner))]
    fn ty(&mut self) -> Result<String> {
        let name = self.name()?;
        Ok(match name.as_str() {
            "result" | "option" if self.at("<") => {
                self.expect("<")?;
                let value = self.ty()?;
                let error = if name == "result" && self.at(",") {
                    self.take()?;
                    self.ty()?
                } else {
                    "String".into()
                };
                self.expect(">")?;
                if name == "option" {
                    format!("Option<{value}>")
                } else {
                    format!("std::result::Result<{value},{error}>")
                }
            }
            "map" if self.at("<") => {
                let (k, v) = self.map_types()?;
                format!("RvMap<{k},{v}>")
            }
            "unit" => "()".into(),
            _ if self.standard.contains(&name) && self.at(".") => {
                self.take()?;
                let item = self.name()?;
                if name == "task" && matches!(item.as_str(), "Group" | "Cache" | "Slot" | "ReadSlot") {
                    self.expect("<")?;
                    let output = self.ty()?;
                    self.expect(">")?;
                    return Ok(format!("rustv_modules::task::{item}<{output}>"));
                }
                if name == "parquet" {
                    format!("rustv_parquet::{item}")
                } else {
                    format!("rustv_modules::{name}::{item}")
                }
            }
            "path" => "std::path::PathBuf".into(),
            "Mount" => "RvMount".into(),
            "Space" => "RvSpace".into(),
            "list" if self.at("<") => {
                self.expect("<")?;
                let element = self.ty()?;
                self.expect(">")?;
                format!("RvList<{element}>")
            }
            "text" => "String".into(),
            "image" => "Image".into(),
            "model" => "glb::Handle".into(),
            "bytes" => "std::sync::Arc<[u8]>".into(),
            "int" => "u64".into(),
            "f32" | "f64" => name.to_owned(),
            "bool" => "bool".into(),
            _ => self.qualified(name)?,
        })
    }

    fn record(&mut self, json: bool) -> Result<String> {
        #[cfg(rv_scanner)]
        let layout = {
            let words = self.words.as_slice();
            let end = words.iter().position(|w| w == ";").unwrap_or(words.len());
            let tokens = words[..(end + 1).min(words.len())].to_vec();
            super::scanner::record_fields(tokens)
        };
        #[cfg(rv_scanner)]
        let before = self.words.len();
        self.expect("struct")?;
        let name = self.name()?;
        self.exports.push(format!("rv_{name}"));
        self.expect("(")?;
        let mut fields = Vec::new();
        let mut args = Vec::new();
        let mut init = Vec::new();
        while !self.at(")") {
            let ty = self.ty()?;
            #[cfg(rv_scanner)]
            if let Some(layout) = &layout {
                if layout.get(fields.len()).copied() != Some(before - self.words.len()) {
                    return Err("invalid record field declaration".into());
                }
            }
            let field = format!("p_{}", self.name()?);
            args.push(format!("{field}: {ty}"));
            let rename = if json {
                format!("#[serde(rename = {:?})] ", &field[2..])
            } else {
                String::new()
            };
            fields.push(format!("{rename}pub {field}: {ty}"));
            init.push(field);
            if !self.at(",") {
                break;
            }
            self.take()?;
        }
        self.expect(")")?;
        self.expect(";")?;
        let attrs = if json {
            "#[derive(rustv_modules::serde::Serialize,rustv_modules::serde::Deserialize)] #[serde(crate = \"rustv_modules::serde\")] "
        } else {
            ""
        };
        #[cfg(rv_scanner)]
        return Ok(super::scanner::render_record(
            name,
            attrs.into(),
            fields,
            args,
            init,
        ));
        #[cfg(not(rv_scanner))]
        Ok(format!("{attrs}#[derive(Clone)] pub struct rv_{name} {{ {} }}\n pub async fn rv_{name}({}) -> rv_{name} {{ rv_{name} {{ {} }} }}\n",
            fields.join(","), args.join(","), init.join(",")))
    }

    fn enumeration(&mut self) -> Result<String> {
        self.expect("enum")?;
        let name = self.name()?;
        self.exports.push(format!("rv_{name}"));
        self.expect("{")?;
        let mut variants = Vec::new();
        while !self.at("}") {
            let mut variant = format!("v_{}", self.name()?);
            if self.at("(") || self.at("{") {
                let named = self.at("{");
                let close = if named { "}" } else { ")" };
                self.take()?;
                let mut fields = Vec::new();
                while !self.at(close) {
                    let ty = self.ty()?;
                    fields.push(if named {
                        format!("p_{}: {ty}", self.name()?)
                    } else {
                        ty
                    });
                    if !self.at(",") {
                        break;
                    }
                    self.take()?;
                }
                self.expect(close)?;
                let fields = fields.join(", ");
                variant.push_str(&if named {
                    format!(" {{ {fields} }}")
                } else {
                    format!("({fields})")
                });
            }
            variants.push(variant);
            if !self.at(",") {
                break;
            }
            self.take()?;
        }
        self.expect("}")?;
        Ok(format!(
            "#[derive(Clone)] pub enum rv_{name} {{ {} }}\n",
            variants.join(", ")
        ))
    }

    fn path_separator(&mut self) -> Result<()> {
        self.expect(":")?;
        self.expect(":")
    }

    fn named_entries<F>(&mut self, mut entry: F) -> Result<String>
    where
        F: FnMut(&mut Self) -> Result<String>,
    {
        self.expect("{")?;
        let mut fields = Vec::new();
        while !self.at("}") {
            let name = self.name()?;
            self.expect(":")?;
            fields.push(format!("p_{name}: {}", entry(self)?));
            if !self.at(",") {
                break;
            }
            self.take()?;
        }
        self.expect("}")?;
        Ok(format!("{{ {} }}", fields.join(", ")))
    }

    fn construct_named_type(&mut self, name: &str, scope: &Scope) -> Result<String> {
        self.path_separator()?;
        let mut target = format!("rv_{name}");
        if !self.at("{") {
            target.push_str(&format!("::v_{}", self.name()?));
            if self.at("(") {
                return self.call(&target, scope);
            }
            if !self.at(":") {
                return Ok(target);
            }
            self.path_separator()?;
        }
        let fields = self.named_entries(|p| p.expression(scope, 0))?;
        Ok(format!("{target} {fields}"))
    }

    fn call(&mut self, target: &str, scope: &Scope) -> Result<String> {
        self.expect("(")?;
        let callback_arg = match target {
            "rustv_modules::task::rv_parallel_map" => Some(1),
            "rustv_modules::task::rv_submit" => Some(2),
            _ => None,
        };
        let mut args = Vec::new();
        if !self.at(")") {
            loop {
                if callback_arg == Some(args.len()) {
                    args.push(format!("rv_{}", self.name()?));
                } else {
                    args.push(self.expression(scope, 0)?);
                }
                if !self.at(",") {
                    break;
                }
                self.take()?;
            }
        }
        self.expect(")")?;
        Ok(format!("{target}({})", args.join(",")))
    }

    fn place(&mut self, scope: &Scope) -> Result<String> {
        let local = self.name()?;
        match scope.bindings.get(&local) {
            None => return Err(format!("unknown local {local}")),
            Some(Binding::Immutable) => {
                return Err(format!("cannot modify immutable binding {local}"))
            }
            Some(Binding::Mutable) => {}
        }
        self.local_fields(&local)
    }

    fn local_fields(&mut self, local: &str) -> Result<String> {
        let mut place = format!("p_{local}");
        while self.at(".") {
            self.take()?;
            place.push_str(".p_");
            place.push_str(&self.name()?);
        }
        Ok(place)
    }

    fn update_collection(&mut self, op: &str, scope: &Scope) -> Result<String> {
        self.expect("(")?;
        let place = self.place(scope)?;
        self.expect(",")?;
        let first = self.expression(scope, 0)?;
        let update = match op {
            "push" => format!("{place}.append(key)"),
            "map_take" => format!("{place}.take_key(key)"),
            "put" | "list_replace" => {
                self.expect(",")?;
                let value = self.expression(scope, 0)?;
                let method = if op == "put" { "insert" } else { "replace_at" };
                format!("let value = {value}; {place}.{method}(key,value)")
            }
            _ => unreachable!(),
        };
        self.expect(")")?;
        Ok(format!("{{let key = {first}; {update}}}"))
    }

    fn expression(&mut self, scope: &Scope, minimum: u8) -> Result<String> {
        let token = self.take()?;
        let mut lhs = match token.as_str() {
            "borrow" | "owned" | "rust_result" | "await_rust" if self.at("(") => {
                self.expect("(")?;
                let value = self.expression(scope, 0)?;
                self.expect(")")?;
                match token.as_str() {
                    "borrow" => format!("&({value})"),
                    "owned" => format!("({value}).to_owned()"),
                    "await_rust" => format!("({value}).await"),
                    _ => format!("({value}).map_err(|error| error.to_string())"),
                }
            }
            "map" if self.at("<") => {
                let (k, v) = self.map_types()?;
                self.expect("(")?;
                self.expect(")")?;
                format!("RvMap::<{k},{v}>::new()")
            }
            "map_take" | "list_replace" if self.at("(") => self.update_collection(&token, scope)?,
            "sorted_by" if self.at("(") => {
                self.expect("(")?;
                let values = self.expression(scope, 0)?;
                self.expect(",")?;
                let name = self.name()?;
                let key = self.qualified(name)?;
                self.expect(")")?;
                format!("rv_sort_keys({values}, {key}).await")
            }
            "none" if self.at("(") => {
                self.expect("(")?;
                self.expect(")")?;
                "Option::None".into()
            }
            "some" | "ok" | "err" if self.at("(") => {
                self.expect("(")?;
                let value = self.expression(scope, 0)?;
                self.expect(")")?;
                let variant = match token.as_str() {
                    "ok" => "Result::Ok",
                    "err" => "Result::Err",
                    _ => "Option::Some",
                };
                format!("{variant}({value})")
            }
            "b" if self.words.as_slice().first().is_some_and(|s| s.starts_with('"')) => {
                let literal = self.take()?;
                format!("std::sync::Arc::<[u8]>::from({literal}.as_bytes())")
            }
            "hex" if self.words.as_slice().first().is_some_and(|s| s.starts_with('"')) => {
                let literal = self.take()?;
                let digits = &literal[1..literal.len() - 1];
                if digits.len() % 2 != 0 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err("hex byte literal requires pairs of hexadecimal digits".into());
                }
                let mut escaped = String::with_capacity(digits.len() * 2);
                for i in (0..digits.len()).step_by(2) {
                    escaped.push_str("\\x");
                    escaped.push_str(&digits[i..i + 2]);
                }
                format!("std::sync::Arc::<[u8]>::from(&b\"{escaped}\"[..])")
            }
            "list" if self.at("<") => {
                self.expect("<")?;
                let element = self.ty()?;
                self.expect(">")?;
                self.expect("(")?;
                self.expect(")")?;
                format!("RvList::<{element}>::new(Vec::new())")
            }
            "[" => {
                let mut values = Vec::new();
                while !self.at("]") {
                    values.push(self.expression(scope, 0)?);
                    if !self.at(",") {
                        break;
                    }
                    self.take()?;
                }
                self.expect("]")?;
                format!("RvList::new(vec![{}])", values.join(","))
            }
            "true" | "false" => token,
            "(" if self.at(")") => {
                self.take()?;
                "()".into()
            }
            "(" => {
                let expr = self.expression(scope, 0)?;
                self.expect(")")?;
                expr
            }
            "!" => format!(
                "(!{{ let operand: bool = {}; operand }})",
                self.expression(scope, 6)?
            ),
            "-" => format!("(-{})", self.expression(scope, 6)?),
            "match" => format!("({})",self.match_body(scope,true)?),
            "if" => {
                let (condition, success) = self.condition(scope)?;
                self.expect("{")?;
                let yes = self.expression(success.as_ref().unwrap_or(scope), 0)?;
                self.expect("}")?;
                self.expect("else")?;
                self.expect("{")?;
                let no = self.expression(scope, 0)?;
                self.expect("}")?;
                format!("(if {condition} {{ {yes} }} else {{ {no} }})")
            }
            _ if token.starts_with('"') => format!("String::from({token})"),
            _ if token.starts_with(|c: char| c.is_ascii_digit()) => {
                if token.contains('.') {
                    if token.ends_with("f64") { token } else { format!("{token}f32") }
                } else {
                    let (digits, base) = match token.get(..2) {
                        Some("0b") => (&token[2..], 2),
                        Some("0o") => (&token[2..], 8),
                        Some("0x") => (&token[2..], 16),
                        _ => (token.as_str(), 10),
                    };
                    let value = u64::from_str_radix(digits, base).map_err(|error| {
                        match error.kind() {
                            std::num::IntErrorKind::PosOverflow => "int exceeds native range",
                            _ => "invalid digits in integer literal",
                        }
                    })?;
                    format!("{value}u64")
                }
            }
            _ if self.at(":") => self.construct_named_type(&token, scope)?,
            _ if scope.bindings.contains_key(&token) && !self.at("(") => {
                let mut place = format!("p_{token}");
                while self.at(".") && self.words.as_slice().get(2).is_none_or(|next| next != "(") {
                    self.take()?;
                    place.push_str(&format!(".p_{}", self.name()?));
                }
                if self.at(".") && !self.external.is_empty() {
                    place
                } else {
                    format!("Clone::clone(&{place})")
                }
            }
            _ if (self.at("(")
                || self.external.contains(&token) && self.at(".")
                || (token == "lantern" || self.standard.contains(&token))
                    && self.at(".")
                    && self.words.as_slice().get(2).is_some_and(|t| t == "("))
                && token.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') =>
            {
                let target = self.qualified(token)?;
                let call = self.call(&target, scope)?;
                if target.starts_with("::") {
                    call
                } else {
                    format!("Box::pin({call}).await")
                }
            }
            _ => return Err(format!("unknown value {token}")),
        };
        loop {
            if self.at(".") {
                self.take()?;
                let name = self.name()?;
                if self.at("(") && !self.external.is_empty() {
                    lhs = self.call(&format!("({lhs}).{name}"), scope)?;
                } else {
                    lhs = format!("({lhs}).p_{name}");
                }
            } else if self.at("[") {
                self.take()?;
                let index = self.expression(scope, 0)?;
                self.expect("]")?;
                lhs = format!("({lhs}).element({index})");
            } else if self.at("?") {
                self.take()?;
                lhs = format!("({lhs})?");
            } else {
                break;
            }
        }
        #[cfg(rv_scanner)]
        {
            let mut values = Vec::new();
            let mut operators = Vec::new();
            while let Some(op) = self.words.as_slice().first() {
                let level = super::scanner::precedence(op);
                if level == 0 || level < minimum {
                    break;
                }
                values.push(lhs);
                operators.push(self.take()?);
                lhs = self.expression(scope, 6)?;
            }
            if !operators.is_empty() {
                values.push(lhs);
                lhs = super::scanner::binary_expression(values, operators);
            }
        }
        #[cfg(not(rv_scanner))]
        while let Some(op) = self.words.as_slice().first() {
            let precedence = match op.as_str() {
                "||" => 1,
                "&&" => 2,
                ">" | "<" | "==" | "!=" | "<=" | ">=" => 3,
                "+" | "-" => 4,
                "*" | "/" | "%" => 5,
                _ => break,
            };
            if precedence < minimum {
                break;
            }
            let op = self.take()?;
            let rhs = self.expression(scope, precedence + 1)?;
            lhs = format!("({lhs} {op} {rhs})");
        }
        Ok(lhs)
    }

    pub(super) fn items(&mut self) -> Result<String> {
        let mut out = String::new();
        while self.words.len() > 0 {
            if self.at("enum") {
                out.push_str(&self.enumeration()?);
            } else if self.at("struct") {
                out.push_str(&self.record(false)?);
            } else if self.at("json") && self.standard.contains("json") {
                self.take()?;
                out.push_str(&self.record(true)?);
            } else {
                out.push_str(&self.function()?);
            }
        }
        Ok(out)
    }

    fn block(&mut self, mut scope: Scope, code: &mut String) -> Result<()> {
        self.expect("{")?;
        code.push_str("{\n");
        while !self.at("}") {
            self.statement(&mut scope, code)?;
        }
        self.expect("}")?;
        code.push_str("}\n");
        Ok(())
    }

    fn starts_assignment(&self) -> bool {
        let words = self.words.as_slice();
        let mut next = 1;
        while words.get(next).is_some_and(|word| word == ".") {
            next += 2;
        }
        words.get(next).is_some_and(|word| {
            matches!(word.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=")
        })
    }

    fn pattern_binding(&mut self, inner: &mut Scope) -> Result<String> {
        let binding = self.name()?;
        if binding == "_" {
            return Ok(binding);
        }
        inner.bindings.insert(binding.clone(), Binding::Immutable);
        Ok(format!("p_{binding}"))
    }

    fn variant_pattern(&mut self, name: &str, inner: &mut Scope) -> Result<String> {
        if name == "_" {
            return Ok("_".into());
        }
        if self.at(":") {
            self.path_separator()?;
            if self.at("{") {
                let fields = self.named_entries(|p| p.pattern_binding(inner))?;
                return Ok(format!("rv_{name} {fields}"));
            }
            let mut variant = format!("rv_{name}::v_{}", self.name()?);
            if self.at("(") {
                self.take()?;
                let mut args = Vec::new();
                while !self.at(")") {
                    args.push(self.pattern_binding(inner)?);
                    if !self.at(",") {
                        break;
                    }
                    self.take()?;
                }
                self.expect(")")?;
                variant.push_str(&format!("({})", args.join(", ")));
            } else if self.at(":") {
                self.path_separator()?;
                variant.push_str(&self.named_entries(|p| p.pattern_binding(inner))?);
            }
            return Ok(variant);
        }
        let variant = match name {
            "ok" => "Result::Ok",
            "err" => "Result::Err",
            "some" => "Option::Some",
            "none" => "Option::None",
            _ => return Err(format!("unknown variant pattern {name}")),
        };
        self.expect("(")?;
        let pattern = if name == "none" {
            variant.to_owned()
        } else {
            format!("{variant}({})", self.pattern_binding(inner)?)
        };
        self.expect(")")?;
        Ok(pattern)
    }

    fn condition(&mut self, scope: &Scope) -> Result<(String, Option<Scope>)> {
        if !self.at("let") {
            return Ok((self.expression(scope, 0)?, None));
        }
        self.take()?;
        let name = self.name()?;
        let mut inner = scope.clone();
        let pattern = self.variant_pattern(&name, &mut inner)?;
        self.expect("=")?;
        let value = self.expression(scope, 0)?;
        Ok((format!("let {pattern} = {value}"), Some(inner)))
    }

    fn match_body(&mut self, scope: &Scope, as_value: bool) -> Result<String> {
        let value = self.expression(scope, 0)?;
        self.expect("{")?;
        let mut code = format!("match {value} {{\n");
        let mut seen = HashSet::new();
        let mut named = false;
        while !self.at("}") {
            let arm = self.name()?;
            let mut inner = scope.clone();
            named |= self.at(":");
            let pattern = self.variant_pattern(&arm, &mut inner)?;
            let key = pattern.split(['(', '{']).next().unwrap().trim_end();
            if seen.contains("_") || !seen.insert(key.to_owned()) {
                return Err("duplicate or unreachable match arm".into());
            }
            code.push_str(&pattern);
            code.push_str(" => ");
            if as_value {
                self.expect("{")?;
                let expr=self.expression(&inner,0)?;
                self.expect("}")?;
                code.push_str(&format!("{{ {expr} }},\n"));
            } else {
                self.block(inner, &mut code)?;
            }
        }
        self.expect("}")?;
        if !named && !seen.contains("_") && !(seen.len() == 2
            && (seen.contains("Result::Ok") && seen.contains("Result::Err")
                || seen.contains("Option::Some") && seen.contains("Option::None"))) {
            return Err("match requires ok/err or some/none arms".into());
        }
        code.push_str("}\n");
        Ok(code)
    }

    fn statement(&mut self, scope: &mut Scope, code: &mut String) -> Result<()> {
        if self.at("match") {
            self.take()?;
            code.push_str(&self.match_body(scope, false)?);
            return Ok(());
        }
        if self.at("for") {
            self.take()?;
            let item = self.name()?;
            self.expect("in")?;
            let collection = self.expression(scope, 0)?;
            let mut scoped = scope.clone();
            scoped.in_loop = true;
            if scoped
                .bindings
                .insert(item.clone(), Binding::Immutable)
                .is_some()
            {
                return Err(format!("duplicate binding {item}"));
            }
            code.push_str(&format!("for p_{item} in ({collection}).elements() "));
            self.block(scoped, code)?;
            return Ok(());
        }
        if self.at("push") || self.at("put") || self.at("map_take") || self.at("list_replace") {
            let op = self.take()?;
            let update = self.update_collection(&op, scope)?;
            self.expect(";")?;
            code.push_str(&format!("let _ = {update};\n"));
            return Ok(());
        }
        if self.at("return") {
            self.take()?;
            if self.at(";") {
                code.push_str("return;\n");
            } else {
                let value = self.expression(scope, 0)?;
                code.push_str(&format!("return {value};\n"));
            }
            return self.expect(";");
        }
        if self.at("while") || self.at("if") {
            let keyword = self.take()?;
            let (guard, success) = self.condition(scope)?;
            if keyword == "while" && guard == "true" {
                code.push_str("loop ");
            } else {
                code.push_str(&format!("{keyword} {guard} "));
            }
            let mut body = success.unwrap_or_else(|| scope.clone());
            body.in_loop |= keyword == "while";
            self.block(body, code)?;
            if keyword == "if" && self.at("else") {
                self.take()?;
                code.push_str("else ");
                if self.at("if") {
                    self.statement(scope, code)?;
                } else {
                    self.block(scope.clone(), code)?;
                }
            }
            return Ok(());
        }
        if self.at("break") || self.at("continue") {
            let keyword = self.take()?;
            if !scope.in_loop {
                return Err(format!("{keyword} outside a loop"));
            }
            code.push_str(&keyword);
            self.expect(";")?;
            code.push_str(";\n");
            return Ok(());
        }
        if self.at("let") {
            self.take()?;
            let (binding, mutable) = if self.at("mut") {
                self.take()?;
                (Binding::Mutable, "mut ")
            } else {
                (Binding::Immutable, "")
            };
            let local = self.name()?;
            let annotation = if self.at(":") {
                self.take()?;
                format!(": {}", self.ty()?)
            } else {
                String::new()
            };
            self.expect("=")?;
            let value = self.expression(scope, 0)?;
            if scope.bindings.insert(local.clone(), binding).is_some() {
                return Err(format!("duplicate binding {local}"));
            }
            code.push_str(&format!("let {mutable}p_{local}{annotation} = {value};\n"));
        } else if self.starts_assignment() {
            let place = self.place(scope)?;
            let op = self.take()?;
            let value = self.expression(scope, 0)?;
            code.push_str(&format!("{place} {op} {value};\n"));
        } else {
            let spawn = self.at("spawn");
            if spawn {
                self.take()?;
            }
            let target = self.name()?;
            let target = self.qualified(target)?;
            let call = self.call(&target, scope)?;
            let mut propagation = String::new();
            while self.at("?") && !spawn {
                self.take()?;
                propagation.push('?');
            }
            if target.starts_with("::") {
                if spawn {
                    return Err("wrap a Rust call in a RustV function to spawn it".into());
                }
                code.push_str(&format!("{call}{propagation};\n"));
            } else if spawn {
                self.spawned = true;
                code.push_str(&format!(
                    "{{let child = {call}; tasks.push(schedule(Box::pin(async move {{ child.await; }})));}}\n"
                ));
            } else {
                code.push_str(&format!("Box::pin({call}).await{propagation};\n"));
            }
        }
        self.expect(";")?;
        Ok(())
    }

    fn function(&mut self) -> Result<String> {
        self.expect("fn")?;
        let name = self.name()?;
        self.exports.push(format!("rv_{name}"));
        if [
            "map_take",
            "list_replace",
            "put",
            "push",
            "list_len",
            "for",
            "print",
            "sleep",
            "spawn",
            "return",
            "let",
            "if",
            "clamp",
            "sqrt",
            "f32_text",
        ]
        .contains(&name.as_str())
        {
            return Err("reserved function name".into());
        }
        self.expect("(")?;
        let mut params = Vec::new();
        let mut scope = Scope::default();
        if !self.at(")") {
            loop {
                let ty = self.ty()?;
                let param = self.name()?;
                if scope
                    .bindings
                    .insert(param.clone(), Binding::Immutable)
                    .is_some()
                {
                    return Err(format!("duplicate parameter {param}"));
                }
                params.push(format!("p_{param}: {ty}"));
                if !self.at(",") {
                    break;
                }
                self.take()?;
            }
        }
        self.expect(")")?;
        let result = if self.at("-") {
            self.take()?;
            self.expect(">")?;
            self.ty()?
        } else {
            "()".into()
        };
        if name == "main" && (!params.is_empty() || !matches!(result.as_str(), "()" | "u64")) {
            return Err("expected fn main()".into());
        }
        self.spawned = false;
        let mut body = String::new();
        self.block(scope, &mut body)?;
        let mut code = format!("pub async fn rv_{name}({}) -> {result} ", params.join(","));
        if self.spawned {
            code.push_str(&format!("{{ let mut tasks = Vec::new(); let result: {result} = async {body}.await; join_tasks(tasks).await; result }}\n"));
        } else {
            code.push_str(&body);
        }
        Ok(code)
    }
}
