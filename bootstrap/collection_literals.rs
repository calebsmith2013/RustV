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

    #[cfg(not(rv_scanner))]
    fn array_items(&mut self, scope: &Scope, start: usize, elem: Id,
                   ty: String, explicit: bool) -> Result<String> {
        let mut wanted = None;
        if explicit {
            if self.at(",") {
                self.discard()?;
                let length = self.take()?;
                wanted = Some(syntax::rv_array_hint(length));
            }
            self.expect(">")?;
        }
        self.expect("[")?;
        self.fixed_array(scope, start, elem, ty, wanted, self.at("]"))
    }

    fn fixed_array(&mut self, scope: &Scope, start: usize, elem: Id,
                   ty: String, wanted: Option<String>, empty: bool) -> Result<String> {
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
        let (code, parameter) = syntax::rv_array_dimension(first as u64, end as u64, |at| {
            let name = &self.words.all[at as usize];
            self.declarations.lengths.contains(name).then(|| name.clone())
        }, || {
            super::super::constants::array_length(
                &self.words.all[first..end], &self.declarations.constants).map(|n| n as u64)
        })?;
        self.words.pos = end;
        let id = if parameter {
            self.declarations.annotation(&self.words.all[first..end])
        } else {
            self.declarations.typing.graph.atom(&code)
        };
        Ok((code, id))
    }

    // Resolve the callee before interpreting an argument as a constant.
    // A source declaration can shadow a prelude operation with ordinary types.
    pub(super) fn call_instantiation(&mut self, target: &str) -> Result<(Vec<String>, Vec<Id>)> {
        // Use the resolved declaration key, including the method owner.
        // Two methods with the same name can have different length slots.
        use syntax::rv_ArrayArgument as Arg;
        let Some((slot, builtin)) = syntax::rv_array_slot(
            target.to_owned(),
            || self.declarations.is_function(target)
                || self.declarations.constructor_fields(target).is_some(),
            || self.declarations.typing.length_slot(target).map(|n| n as u64),
        ) else {
            return self.instantiation();
        };
        let mut ids = Vec::new();
        let (end, types) = syntax::array_arguments(
            self.words.all.clone(), self.words.pos, slot, |at, part| {
                self.words.pos = at;
                let (code, id) = match part {
                    Arg::v_Type => self.collection_argument(true)?,
                    Arg::v_Infer => {
                        self.discard()?;
                        self.collection_argument(false)?
                    }
                    Arg::v_Length(stop) => self.read_array_length(stop as usize)?,
                };
                ids.push(id);
                Ok((self.words.pos, code))
            },
        )?;
        self.words.pos = end;
        self.expect(">")?;
        syntax::rv_array_count(target.to_owned(), builtin, types.len() as u64)?;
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

    #[cfg(rv_scanner)]
    pub(super) fn collection(
        &mut self, scope: &Scope, name: &str, start: usize, site: ExpressionSite<'_>,
    ) -> Result<String> {
        use syntax::rv_CollectionBody::*;
        // At most two explicit arguments, even for a nested map type.
        let mut ids = [UNKNOWN; 2];
        let mut count = 0;
        let head = syntax::rv_collection_head(
            syntax::RvList::from_shared(self.words.all.clone()), self.words.pos as u64,
            name.to_owned(), |pos| {
                self.words.pos = pos as usize;
                let ty = self.collection_argument(true);
                let next = self.words.pos as u64;
                ty.map(|(label, id)| { ids[count] = id; count += 1; (next, label) })
                    .map_err(|message| (next, message))
            },
        );
        let head = head.map_err(|(pos, message)| {
            self.words.pos = pos as usize;
            message
        })?;
        self.words.pos = head.p_next as usize;
        #[cfg(browser_frontend)]
        if !matches!(head.p_body, v_Empty(_)) { self.words.literals.push(start); }

        let kind = head.p_kind;
        let graph = &mut self.declarations.typing.graph;
        let arity = if kind == Collection::v_Map { 2 } else { 1 };
        if count == 0 {
            for id in &mut ids[..arity] { *id = graph.fresh(); }
        }
        let [key, value] = ids;
        match head.p_body {
            v_Fixed(wanted) => {
                return self.fixed_array(scope, start, key, head.p_key, wanted, head.p_incomplete);
            }
            v_Typed => return Ok(syntax::rv_typed_list(head.p_key, self.list_items(scope, start, key)?)),
            _ => {}
        }
        let container = match kind {
            Collection::v_List => "list",
            Collection::v_Set => "set",
            Collection::v_Map => "map",
        };
        let whole = self.declarations.typing.collection_type(start, container, &ids[..arity]);
        if head.p_incomplete {
            self.declarations.typing.graph.incomplete_value(start, whole);
        }
        let code = match head.p_body {
            v_Empty(mut init) => {
                if let ExpressionSite::MutableInitializer { name, binding } = site {
                    if let Some(finish) = syntax::collection_storage(
                        kind, self.words.all.clone(), name, self.words.pos, scope.in_callback,
                        !self.external.is_empty(), |key| scope.bindings.contains_key(key),
                        |key| self.declarations.constructor_fields(key).is_some(),
                    ) {
                        *binding = Binding::v_LocalList(finish as u64);
                        init = format!("Vec::<{}>::new()", head.p_key);
                    }
                }
                init
            }
            v_Loop(mut code) => {
                let element = if kind == Collection::v_Map {
                    self.declarations.typing.graph.map_pair(key, value)
                } else { key };
                self.for_loop(scope, &mut code, Some((kind, element)))?;
                code.push_str(&syntax::rv_comprehension_end(kind, self.at("]"))?);
                self.expect("]")?;
                code
            }
            v_Values(mut code) => {
                code.push_str(&self.ordered_values(scope, kind, whole, key, value)?);
                self.expect("]")?;
                code.push_str("__items }");
                code
            }
            v_Fixed(_) | v_Typed => unreachable!(),
        };
        self.declarations.typing.graph.remember(start, self.words.pos, whole);
        Ok(code)
    }

    #[cfg(not(rv_scanner))]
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
        let kind = syntax::rv_collection_family(name.to_owned());
        let (item, value) = if kind == Collection::v_Map {
            if explicit { self.expect(",")?; }
            self.collection_argument(explicit)?
        } else {
            (String::new(), UNKNOWN)
        };
        if explicit { self.expect(">")?; }
        let literal = self.at("[");
        #[cfg(browser_frontend)]
        if literal { self.words.literals.push(start); }
        let (list, incomplete) = syntax::rv_collection_mode(kind, literal, || {
            self.words.as_slice().get(1).is_some_and(|w| w == "]")
        });
        if list {
            self.take()?;
            let items = self.list_items(scope, start, key)?;
            return Ok(syntax::rv_typed_list(arg, items));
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
        if incomplete {
            self.declarations.typing.graph.incomplete_value(start, whole);
        }
        if !literal {
            self.expect("(")?;
            self.expect(")")?;
            self.declarations
                .typing
                .graph
                .remember(start, self.words.pos, whole);
            if let ExpressionSite::MutableInitializer { name, binding } = site {
                if let Some(finish) = syntax::collection_storage(
                    kind, self.words.all.clone(), name, self.words.pos, scope.in_callback,
                    !self.external.is_empty(), |key| scope.bindings.contains_key(key),
                    |key| self.declarations.constructor_fields(key).is_some(),
                ) {
                    *binding = Binding::v_LocalList(finish as u64);
                    return Ok(format!("Vec::<{arg}>::new()"));
                }
            }
            return Ok(syntax::rv_collection_code(kind, arg, item, true));
        }
        self.take()?;
        let ty = syntax::rv_collection_code(kind, arg, item, false);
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
