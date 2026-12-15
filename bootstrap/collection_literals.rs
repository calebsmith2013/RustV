// SPDX-License-Identifier: GPL-3.0-only
//! Literal construction and comprehension sinks share ordinary loop lowering.
use super::{Parser, Result, Scope};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Collection {
    List,
    Map,
    Set,
}

impl Collection {
    pub(super) fn insert(self) -> &'static str {
        match self {
            Self::List => "RvList::append(&mut __items, __item);",
            Self::Set => "RvSet::insert(&mut __items, __item);",
            Self::Map => {
                "let (__key, __value) = __item; RvMap::insert(&mut __items, __key, __value);"
            }
        }
    }
}

impl Parser {
    pub(super) fn list_literal(&mut self, scope: &Scope) -> Result<String> {
        if self.at("for") {
            let mut code = String::from("{ let mut __items = RvList::new(Vec::new());\n");
            self.for_loop(scope, &mut code, Some(Collection::List))?;
            if !self.at("]") {
                return Err(
                    "expected ] after a list comprehension. Use .. to combine lists".into(),
                );
            }
            self.take()?;
            code.push_str("__items }");
            return Ok(code);
        }
        let first = self.words.pos - 1;
        let element = self.declarations.typing.graph.fresh();
        let list = self.declarations.typing.graph.term("list", vec![element]);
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

    pub(super) fn collection(
        &mut self,
        scope: &Scope,
        name: &str,
        _first: usize,
    ) -> Result<String> {
        let (kind, ty) = if name == "map" {
            let (key, value) = if self.at("<") {
                self.map_types()?
            } else {
                ("_".to_owned(), "_".to_owned())
            };
            (Collection::Map, format!("RvMap<{key},{value}>"))
        } else {
            let element = if self.at("<") {
                self.take()?;
                let element = self.read_type(true)?;
                self.expect(">")?;
                element
            } else {
                "_".to_owned()
            };
            if name == "set" {
                (Collection::Set, format!("RvSet<{element}>"))
            } else {
                (Collection::List, format!("RvList<{element}>"))
            }
        };
        if !self.at("[") {
            self.expect("(")?;
            self.expect(")")?;
            let empty = if kind == Collection::List {
                "Vec::new()"
            } else {
                ""
            };
            return Ok(format!("{}::new({empty})", ty.replacen('<', "::<", 1)));
        }
        #[cfg(browser_frontend)]
        self.words.literals.push(_first);
        self.take()?;
        if kind == Collection::List {
            let items = self.list_literal(scope)?;
            return Ok(format!("{{ let __typed: {ty} = {items}; __typed }}"));
        }
        let mut code = format!("{{ let mut __items: {ty} = ");
        let empty = if kind == Collection::Set {
            "RvSet::new()"
        } else {
            "RvMap::new()"
        };
        if self.at("for") {
            code.push_str(empty);
            code.push_str(";\n");
            self.for_loop(scope, &mut code, Some(kind))?;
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
                    let source = self.expression(scope, 0)?;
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
                    let key = self.expression(scope, 0)?;
                    if kind == Collection::Map {
                        if !self.at("=") || self.words.as_slice().get(1).is_none_or(|s| s != ">") {
                            return Err("expected => between a map key and its value".into());
                        }
                        self.words.pos += 2;
                        let value = self.expression(scope, 0)?;
                        code.push_str(&format!("RvMap::insert(&mut __items, {key}, {value}); "));
                    } else {
                        code.push_str(&format!("RvSet::insert(&mut __items, {key}); "));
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
        code.push_str("__items }");
        Ok(code)
    }
}
