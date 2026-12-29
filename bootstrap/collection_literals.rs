// SPDX-License-Identifier: GPL-3.0-only
//! Literal construction and comprehension sinks share ordinary loop lowering.
use super::super::inference::{Id, UNKNOWN};
use super::{syntax, Binding, ExpressionSite, Parser, Result, Scope};

pub(super) use super::syntax::rv_LiteralFamily as Collection;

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
            let mut code = syntax::rv_comprehension_start(Collection::v_List, String::new());
            self.for_loop(scope, &mut code, Some((Collection::v_List, element)))?;
            let end = syntax::rv_comprehension_end(Collection::v_List, self.at("]"))?;
            self.take()?;
            code.push_str(&end);
            self.declarations
                .typing
                .graph
                .remember(first, self.words.pos, list);
            return Ok(code);
        }
        let code = self.list_values(scope, list, element)?;
        self.declarations.typing.graph.remember(first, self.words.pos, list);
        Ok(code)
    }

    fn array_items(&mut self, scope: &Scope, start: usize, elem: Id,
                   ty: String, explicit: bool) -> Result<String> {
        let mut wanted = None;
        if explicit {
            if self.at(",") {
                self.discard()?;
                let length = self.take()?;
                wanted = Some(length.strip_prefix("@#").unwrap_or(&length).to_owned());
            }
            self.expect(">")?;
        }
        self.expect("[")?;
        let empty = self.at("]");
        let (code, len) = self.array_values(scope, elem, ty, wanted)?;
        let graph = &mut self.declarations.typing.graph;
        let array = graph.term("array", [elem, len]);
        if empty { graph.incomplete_value(start, array); }
        graph.remember(start, self.words.pos, array);
        Ok(code)
    }

    fn read_array_length(&mut self, end: usize) -> Result<(String, Id)> {
        let first = self.words.pos;
        // Errors refer to the last consumed token. Highlight the expression
        // (or its closing delimiter if empty) instead of the preceding comma.
        self.discard()?;
        if end == first + 1 && self.declarations.lengths.contains(&self.words.all[first]) {
            let id = self.declarations.annotation(&self.words.all[first..end]);
            return Ok((format!("rv_{}", self.words.all[first]), id));
        }
        if self.words.all[first..end].iter().any(|name| self.declarations.lengths.contains(name)) {
            return Err("use the const length on its own. Arithmetic on generic lengths is unsupported".into());
        }
        let n = super::super::constants::array_length(
            &self.words.all[first..end], &self.declarations.constants)?;
        self.words.pos = end;
        let n = n.to_string();
        let id = self.declarations.typing.graph.atom(&n);
        Ok((n, id))
    }

    // Resolve the callee before interpreting an argument as a constant.
    // A source declaration can shadow a prelude operation with ordinary types.
    pub(super) fn call_instantiation(&mut self, target: &str) -> Result<(Vec<String>, Vec<Id>)> {
        // Use the resolved declaration key, including the method owner.
        // Two methods with the same name can have different length slots.
        let builtin = super::operations::fixed_array(target) && !self.declarations.is_function(target)
            && self.declarations.constructor_fields(target).is_none();
        let slot = if builtin { 1 } else if let Some(n) = self.declarations.typing.length_slot(target) {
            n
        } else {
            return self.instantiation();
        };
        let mut types = Vec::new();
        let mut ids = Vec::new();
        loop {
            let (code, id) = if types.len() != slot {
                self.collection_argument(true)?
            } else if self.at("_") {
                self.discard()?;
                self.collection_argument(false)?
            } else {
                let end = syntax::length_argument_end(self.words.all.clone(), self.words.pos);
                self.read_array_length(end)?
            };
            types.push(code);
            ids.push(id);
            if !self.at(",") { break; }
            self.discard()?;
            if self.at(">") && types.len() > slot { break; }
        }
        self.expect(">")?;
        if builtin && types.len() != 2 {
            return Err(format!("{} expects an element type and a constant length", &target[3..]));
        }
        Ok((types, ids))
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
            #[cfg(browser_frontend)]
            self.words.literals.push(start);
            return self.array_items(scope, start, key, arg, explicit);
        }
        let (kind, ty, value) = match name {
            "map" => {
                if explicit {
                    self.expect(",")?;
                }
                let (item, value) = self.collection_argument(explicit)?;
                (Collection::v_Map, format!("RvMap<{arg},{item}>"), value)
            }
            "set" => (Collection::v_Set, format!("RvSet<{arg}>"), UNKNOWN),
            _ => (Collection::v_List, format!("RvList<{arg}>"), UNKNOWN),
        };
        if explicit {
            self.expect(">")?;
        }
        if self.at("[") {
            #[cfg(browser_frontend)]
            self.words.literals.push(start);
            if kind == Collection::v_List {
                self.take()?;
                let items = self.list_items(scope, start, key)?;
                return Ok(format!("{{ let __typed: {ty} = {items}; __typed }}"));
            }
        }
        let args = if kind == Collection::v_Map {
            vec![key, value]
        } else {
            vec![key]
        };
        let container = match kind {
            Collection::v_Map => "map",
            Collection::v_Set => "set",
            Collection::v_List => "list",
        };
        let whole = self.declarations.typing.collection_type(start, container, &args);
        if !self.at("[") || self.words.as_slice().get(1).is_some_and(|w| w == "]") {
            self.declarations.typing.graph.incomplete_value(start, whole);
        }
        if !self.at("[") {
            self.expect("(")?;
            self.expect(")")?;
            let empty = if kind == Collection::v_List {
                "Vec::new()"
            } else {
                ""
            };
            self.declarations
                .typing
                .graph
                .remember(start, self.words.pos, whole);
            if let ExpressionSite::MutableInitializer { name, binding } = site {
                if kind == Collection::v_List && self.at(";") && !scope.in_callback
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
        let mut code;
        let end;
        if self.at("for") {
            code = syntax::rv_comprehension_start(kind, ty);
            let element = if kind == Collection::v_Map {
                self.declarations.typing.graph.map_pair(key, value)
            } else {
                key
            };
            self.for_loop(scope, &mut code, Some((kind, element)))?;
            end = syntax::rv_comprehension_end(kind, self.at("]"))?;
        } else {
            code = format!("{{ let mut __items: {ty} = ");
            code.push_str(&self.ordered_values(scope, kind, whole, key, value)?);
            end = "__items }".to_owned();
        }
        self.expect("]")?;
        self.declarations
            .typing
            .graph
            .remember(start, self.words.pos, whole);
        code.push_str(&end);
        Ok(code)
    }
}

// Only the host parser needs semantic type IDs. Share the token vector
// with the RustV parser, including for nested collection expressions.
#[cfg(rv_scanner)]
struct Operands {
    whole: Id,
    item: Id,
    value: Id,
    length: Option<Id>,
}

#[cfg(rv_scanner)]
impl Parser {
    fn literal_operand(
        &mut self, scope: &Scope, types: &mut Operands, pos: u64, slot: syntax::rv_LiteralSlot,
    ) -> std::result::Result<(u64, String), (u64, String)> {
        use syntax::rv_LiteralSlot::*;
        self.words.pos = pos as usize;
        let code = match slot {
            v_Length(end) => self.read_array_length(end as usize).map(|(code, id)| {
                types.length = Some(id);
                code
            }),
            _ => {
                let expected = match slot {
                    v_Item => types.item,
                    v_Spread => types.whole,
                    v_Value => types.value,
                    v_Count => self.declarations.typing.graph.atom("int"),
                    v_Length(_) => unreachable!(),
                };
                self.expression(scope, 0).map(|code| {
                    self.expect_expression(scope, pos as usize, expected);
                    code
                })
            }
        };
        let next = self.words.pos as u64;
        code.map(|value| (next, value)).map_err(|message| (next, message))
    }

    fn literal_cursor(
        &mut self, parsed: std::result::Result<syntax::rv_LiteralBody, (u64, String)>,
    ) -> Result<syntax::rv_LiteralBody> {
        match parsed {
            Ok(body) => {
                self.words.pos = body.p_next as usize;
                Ok(body)
            }
            Err((pos, issue)) => {
                self.words.pos = pos as usize;
                Err(issue)
            }
        }
    }

    fn list_values(&mut self, scope: &Scope, whole: Id, item: Id) -> Result<String> {
        let mut types = Operands { whole, item, value: UNKNOWN, length: None };
        let parsed = syntax::rv_sequence_literal(
            syntax::RvList::from_shared(self.words.all.clone()), self.words.pos as u64,
            false, String::new(), None,
            |at, slot| self.literal_operand(scope, &mut types, at, slot),
        );
        let body = self.literal_cursor(parsed)?;
        self.expect("]")?;
        Ok(body.p_code)
    }

    fn array_values(
        &mut self, scope: &Scope, item: Id, ty: String, wanted: Option<String>,
    ) -> Result<(String, Id)> {
        let mut types = Operands { whole: UNKNOWN, item, value: UNKNOWN, length: None };
        let parsed = syntax::rv_sequence_literal(
            syntax::RvList::from_shared(self.words.all.clone()), self.words.pos as u64,
            true, ty, wanted,
            |at, slot| self.literal_operand(scope, &mut types, at, slot),
        );
        let body = self.literal_cursor(parsed)?;
        self.expect("]")?;
        let len = types.length.unwrap_or_else(|| self.declarations.typing.graph.atom(&body.p_size));
        Ok((body.p_code, len))
    }

    fn ordered_values(
        &mut self, scope: &Scope, kind: Collection, whole: Id, item: Id, value: Id,
    ) -> Result<String> {
        let mut types = Operands { whole, item, value, length: None };
        let parsed = syntax::rv_ordered_literal(
            syntax::RvList::from_shared(self.words.all.clone()), self.words.pos as u64,
            kind == Collection::v_Map,
            |at, slot| self.literal_operand(scope, &mut types, at, slot),
        );
        Ok(self.literal_cursor(parsed)?.p_code)
    }
}


#[cfg(not(rv_scanner))]
impl Parser {
    fn list_values(&mut self, scope: &Scope, list: Id, element: Id) -> Result<String> {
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
                return Ok(format!("RvList::repeat({value},{count})"));
            }
            values.push((spread, value));
            if !self.at(",") {
                break;
            }
            self.take()?;
        }
        self.expect("]")?;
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

    fn array_values(
        &mut self, scope: &Scope, elem: Id, ty: String, wanted: Option<String>,
    ) -> Result<(String, Id)> {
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
        let repeated = repeat.is_some();
        let (size, len) = repeat.unwrap_or_else(|| {
            let size = values.len().to_string();
            let len = self.declarations.typing.graph.atom(&size);
            (size, len)
        });
        if let Some(n) = wanted {
            let actual = size.strip_prefix("rv_").unwrap_or(&size);
            if n != actual { return Err(format!("expected {n} array elements, got {actual}")); }
        }
        let items = values.join(",");
        let code = if repeated {
            format!("RvArray::<{ty},{size}>::repeat({items})")
        } else {
            format!("RvArray::<{ty},{size}>([{items}])")
        };
        Ok((code, len))
    }

    fn ordered_values(
        &mut self, scope: &Scope, kind: Collection, whole: Id, key: Id, value: Id,
    ) -> Result<String> {
        let name = if kind == Collection::v_Map { "map" } else { "set" };
        let mut code = String::new();
        let empty = if kind == Collection::v_Set {
            "RvSet::new()"
        } else {
            "RvMap::new()"
        };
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
                    let method = if kind == Collection::v_Set {
                        "RvSet::elements"
                    } else {
                        "RvMap::pairs"
                    };
                    code.push_str(&format!(
                        "for __item in {method}(&({source})) {{ {} }} ",
                        syntax::rv_comprehension_sink(kind)
                    ));
                }
            } else {
                let at = self.words.pos;
                let key_code = self.expression(scope, 0)?;
                self.expect_expression(scope, at, key);
                if kind == Collection::v_Map {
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
        Ok(code)
    }
}
