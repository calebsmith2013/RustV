// SPDX-License-Identifier: GPL-3.0-only
//! Literal construction and comprehension sinks share ordinary loop lowering.
use super::super::inference::{Id, UNKNOWN};
use super::{syntax, Binding, ExpressionSite, Parser, Result, Scope};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Collection {
    List,
    Map,
    Set,
}

impl Collection {
    pub(super) fn insert(self) -> &'static str {
        match self {
            Self::List => "__items.push(__item);",
            Self::Set => "RvSet::insert(&mut __items, __item);",
            Self::Map => {
                "let (__key, __value) = __item; RvMap::insert(&mut __items, __key, __value);"
            }
        }
    }
}

impl Parser {
    pub(super) fn list_literal(&mut self, scope: &Scope) -> Result<String> {
        let first = self.words.pos - 1;
        let item = self.declarations.typing.graph.fresh();
        self.list_items(scope, first, item)
    }

    fn list_items(&mut self, scope: &Scope, first: usize, element: Id) -> Result<String> {
        let list = self.declarations.typing.graph.term("list", [element]);
        if self.at("]") {
            self.declarations.typing.graph.incomplete_value(first, list);
        }
        if self.at("for") {
            let mut code = String::from("{ let mut __items = Vec::new();\n");
            self.for_loop(scope, &mut code, Some((Collection::List, element)))?;
            if !self.at("]") {
                return Err(
                    "expected ] after a list comprehension. Use .. to combine lists".into(),
                );
            }
            self.take()?;
            code.push_str("RvList::from_vec(__items) }");
            self.declarations
                .typing
                .graph
                .remember(first, self.words.pos, list);
            return Ok(code);
        }
        let mut values = Vec::new();
        while !self.at("]") {
            let spread = self.at("..");
            if spread {
                self.take()?;
                if self.at("]") || self.at(",") || self.at(";") {
                    return Err("expected a list expression after .. in a list literal".into());
                }
            }
            let start = self.words.pos;
            let value = self.expression(scope, 0)?;
            self.expect_expression(scope, start, if spread { list } else { element });
            if self.at(";") {
                if spread || !values.is_empty() {
                    return Err(
                        "a repeated list needs one value before ;, as in [value; count]".into(),
                    );
                }
                self.take()?;
                let start = self.words.pos;
                let count = self.expression(scope, 0)?;
                let int = self.declarations.typing.graph.atom("int");
                self.expect_expression(scope, start, int);
                self.expect("]")?;
                self.declarations.typing.graph.remember(first, self.words.pos, list);
                return Ok(format!("RvList::repeat({value},{count})"));
            }
            values.push((spread, value));
            if !self.at(",") {
                break;
            }
            self.take()?;
        }
        self.expect("]")?;
        self.declarations.typing.graph.remember(first, self.words.pos, list);
        if !values.iter().any(|(spread, _)| *spread) {
            let items = values.into_iter().map(|(_, v)| v).collect::<Vec<_>>();
            return Ok(format!("RvList::new(vec![{}])", items.join(",")));
        }
        // Evaluate in source order. extend_list can reuse the first list's
        // allocation and preserves any snapshots when appending to it.
        let mut code = String::from("{ let mut __items = RvList::new(Vec::new()); ");
        for (spread, value) in values {
            let method = if spread { "extend_list" } else { "append" };
            code.push_str(&format!("RvList::{method}(&mut __items, {value}); "));
        }
        code.push_str("__items }");
        Ok(code)
    }

    fn array_items(&mut self, scope: &Scope, start: usize, elem: Id,
                   ty: String, explicit: bool) -> Result<String> {
        let mut wanted = None;
        if explicit {
            if self.at(",") {
                self.discard()?;
                wanted = Some(self.take()?.parse::<usize>()
                    .map_err(|_| "an array length must be a constant int")?);
            }
            self.expect(">")?;
        }
        self.expect("[")?;
        let mut values = Vec::new();
        let mut repeat = None;
        while !self.at("]") {
            let first = self.words.pos;
            values.push(self.expression(scope, 0)?);
            self.expect_expression(scope, first, elem);
            if self.at(";") {
                if values.len() != 1 { return Err("a repeated array needs one value before ;".into()); }
                self.discard()?;
                let end = self.words.as_slice().iter().position(|w| w == "]")
                    .ok_or("expected ] after array length")?;
                repeat = Some(self.read_array_length(self.words.pos + end)?);
                break;
            }
            if !self.at(",") { break; }
            self.discard()?;
        }
        self.expect("]")?;
        let size = repeat.unwrap_or(values.len());
        if let Some(n) = wanted {
            if n != size { return Err(format!("expected {n} array elements, got {size}")); }
        }
        let graph = &mut self.declarations.typing.graph;
        let len = graph.atom(&size.to_string());
        let array = graph.term("array", [elem, len]);
        if values.is_empty() { graph.incomplete_value(start, array); }
        graph.remember(start, self.words.pos, array);
        let items = values.join(",");
        if repeat.is_some() {
            Ok(format!("RvArray::<{ty},{size}>::repeat({items})"))
        } else {
            Ok(format!("RvArray::<{ty},{size}>([{items}])"))
        }
    }

    fn read_array_length(&mut self, end: usize) -> Result<usize> {
        let first = self.words.pos;
        // Errors refer to the last consumed token. Highlight the expression
        // (or its closing delimiter if empty) instead of the preceding comma.
        self.discard()?;
        let n = super::super::constants::array_length(
            &self.words.all[first..end], &self.declarations.constants)?;
        self.words.pos = end;
        Ok(n)
    }

    // Resolve the callee before interpreting an argument as a constant.
    // A source declaration can shadow a prelude operation with ordinary types.
    pub(super) fn call_instantiation(&mut self, target: &str) -> Result<(Vec<String>, Vec<Id>)> {
        if !super::operations::fixed_array(target) || self.declarations.is_function(target)
            || self.declarations.constructor_fields(target).is_some()
        {
            return self.instantiation();
        }
        let (element, item) = self.collection_argument(true)?;
        if self.at(">") {
            self.discard()?;
            return Err(format!("{} expects an element type and a constant length", &target[3..]));
        }
        self.expect(",")?;
        let (length, size) = if self.at("_") {
            self.discard()?;
            self.collection_argument(false)?
        } else {
            let end = syntax::length_argument_end(self.words.all.clone(), self.words.pos);
            let value = self.read_array_length(end)?.to_string();
            let slot = self.declarations.typing.graph.atom(&value);
            (value, slot)
        };
        if self.at(",") { self.discard()?; }
        self.expect(">")?;
        Ok((vec![element, length], vec![item, size]))
    }

    fn collection_argument(&mut self, explicit: bool) -> Result<(String, Id)> {
        if !explicit {
            return Ok(("_".into(), self.declarations.typing.graph.fresh()));
        }
        let first = self.words.pos;
        let code = self.read_type(true)?;
        let ty = self
            .declarations
            .annotation(&self.words.all[first..self.words.pos]);
        Ok((code, ty))
    }

    pub(super) fn collection(
        &mut self, scope: &Scope, name: &str, start: usize, site: ExpressionSite<'_>,
    ) -> Result<String> {
        let explicit = self.at("<");
        if explicit {
            self.take()?;
        }
        let (arg, key) = self.collection_argument(explicit)?;
        if name == "array" {
            return self.array_items(scope, start, key, arg, explicit);
        }
        let (kind, ty, value) = match name {
            "map" => {
                if explicit {
                    self.expect(",")?;
                }
                let (item, value) = self.collection_argument(explicit)?;
                (Collection::Map, format!("RvMap<{arg},{item}>"), value)
            }
            "set" => (Collection::Set, format!("RvSet<{arg}>"), UNKNOWN),
            _ => (Collection::List, format!("RvList<{arg}>"), UNKNOWN),
        };
        if explicit {
            self.expect(">")?;
        }
        if self.at("[") {
            #[cfg(browser_frontend)]
            self.words.literals.push(start);
            if kind == Collection::List {
                self.take()?;
                let items = self.list_items(scope, start, key)?;
                return Ok(format!("{{ let __typed: {ty} = {items}; __typed }}"));
            }
        }
        let args = if kind == Collection::Map {
            vec![key, value]
        } else {
            vec![key]
        };
        let container = match kind {
            Collection::Map => "map",
            Collection::Set => "set",
            Collection::List => "list",
        };
        let whole = self.declarations.typing.graph.term(container, args);
        if !self.at("[") || self.words.as_slice().get(1).is_some_and(|w| w == "]") {
            self.declarations.typing.graph.incomplete_value(start, whole);
        }
        if !self.at("[") {
            self.expect("(")?;
            self.expect(")")?;
            let empty = if kind == Collection::List {
                "Vec::new()"
            } else {
                ""
            };
            self.declarations
                .typing
                .graph
                .remember(start, self.words.pos, whole);
            if let ExpressionSite::MutableInitializer { name, binding } = site {
                if kind == Collection::List && self.at(";") && !scope.in_callback
                    && self.external.is_empty()
                    && !scope.bindings.contains_key("push") && !scope.bindings.contains_key("list_len")
                    && self.declarations.constructor_fields("rv_list_len").is_none()
                    && self.declarations.constructor_fields("rv_push").is_none()
                {
                    if let Some(finish) = syntax::local_list(self.words.all.clone(), name, self.words.pos + 1) {
                        *binding = Binding::LocalList { finish };
                        return Ok(format!("Vec::<{arg}>::new()"));
                    }
                }
            }
            return Ok(format!("{}::new({empty})", ty.replacen('<', "::<", 1)));
        }
        self.take()?;
        let mut code = format!("{{ let mut __items: {ty} = ");
        let empty = if kind == Collection::Set {
            "RvSet::new()"
        } else {
            "RvMap::new()"
        };
        if self.at("for") {
            code.push_str(empty);
            code.push_str(";\n");
            let element = if kind == Collection::Map {
                self.declarations.typing.graph.map_pair(key, value)
            } else {
                key
            };
            self.for_loop(scope, &mut code, Some((kind, element)))?;
            if !self.at("]") {
                return Err(format!("expected ] after a {name} comprehension"));
            }
        } else {
            // A leading spread can share its tree until the first edit.
            let mut first = true;
            if !self.at("..") {
                code.push_str(empty);
                code.push_str("; ");
            }
            while !self.at("]") {
                if self.at("..") {
                    self.take()?;
                    if self.at(",") || self.at("]") {
                        return Err(format!("expected a {name} expression after .."));
                    }
                    let at = self.words.pos;
                    let source = self.expression(scope, 0)?;
                    self.expect_expression(scope, at, whole);
                    if first {
                        code.push_str(&format!("{source}; "));
                    } else {
                        let method = if kind == Collection::Set {
                            "RvSet::elements"
                        } else {
                            "RvMap::pairs"
                        };
                        code.push_str(&format!(
                            "for __item in {method}(&({source})) {{ {} }} ",
                            kind.insert()
                        ));
                    }
                } else {
                    let at = self.words.pos;
                    let key_code = self.expression(scope, 0)?;
                    self.expect_expression(scope, at, key);
                    if kind == Collection::Map {
                        if !self.at("=") || self.words.as_slice().get(1).is_none_or(|s| s != ">") {
                            return Err("expected => between a map key and its value".into());
                        }
                        self.words.pos += 2;
                        let at = self.words.pos;
                        let value_code = self.expression(scope, 0)?;
                        self.expect_expression(scope, at, value);
                        code.push_str(&format!(
                            "RvMap::insert(&mut __items, {key_code}, {value_code}); "
                        ));
                    } else {
                        code.push_str(&format!("RvSet::insert(&mut __items, {key_code}); "));
                    }
                }
                first = false;
                if !self.at(",") {
                    break;
                }
                self.take()?;
            }
        }
        self.expect("]")?;
        self.declarations
            .typing
            .graph
            .remember(start, self.words.pos, whole);
        code.push_str("__items }");
        Ok(code)
    }
}
