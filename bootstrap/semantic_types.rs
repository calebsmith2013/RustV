// SPDX-License-Identifier: GPL-3.0-only
//! Collect structural types directly from declaration tokens. The full
//! parser owns syntax diagnostics. Unresolved host and nominal types stay
//! opaque here, including aliases which can name any of these shapes.
use super::inference::{Graph, Id, UNKNOWN};
use super::signatures;
use std::collections::HashMap;

#[path = "standard_types.rs"]
mod standard;

#[derive(Default)]
enum Shape {
    #[default]
    Opaque,
    Inferred,
    Scalar(&'static str),
    Record(String),
    Parameter(usize),
    Composite(&'static str, Vec<Shape>),
}

impl Shape {
    fn read(words: &[String], names: &[&str]) -> Self {
        let mut pos = 0;
        let result = Self::parse(words, &mut pos, names, 0);
        if pos == words.len() {
            result.unwrap_or_default()
        } else {
            Self::Opaque
        }
    }

    fn parse(words: &[String], pos: &mut usize, names: &[&str], depth: usize) -> Option<Self> {
        if depth > 96 {
            return None;
        }
        let name = words.get(*pos)?.as_str();
        *pos += 1;
        if name == "_" {
            return Some(Self::Inferred);
        }
        if let Some(index) = names.iter().position(|&n| n == name) {
            return Some(Self::Parameter(index));
        }
        let name = if words.get(*pos).is_some_and(|w| w == ".") {
            let member = words.get(*pos + 1)?;
            *pos += 2;
            match (name, member.as_str()) {
                ("json", "Value") => return Some(Self::Scalar("json.Value")),
                ("iter", "Iter") => "iter.Iter",
                _ => return Some(Self::Opaque),
            }
        } else {
            name
        };
        const SCALARS: &[&str] = &[
            "int", "i64", "f32", "f64", "bool", "unit", "text", "bytes", "path",
        ];
        if let Some(&atom) = SCALARS.iter().find(|&&atom| atom == name) {
            return Some(Self::Scalar(atom));
        }
        let (kind, end) = if name == "(" {
            ("tuple", ")")
        } else {
            if words.get(*pos)? != "<" {
                return Some(Self::Opaque);
            }
            *pos += 1;
            (
                match name {
                    "iter.Iter" => "iter.Iter",
                    "list" => "list",
                    "set" => "set",
                    "map" => "map",
                    "option" => "option",
                    "result" => "result",
                    _ => return None,
                },
                ">",
            )
        };
        let mut parts = Vec::new();
        let mut comma = false;
        while words.get(*pos)? != end {
            parts.push(Self::parse(words, pos, names, depth + 1)?);
            if words.get(*pos)? != "," {
                break;
            }
            comma = true;
            *pos += 1;
        }
        if words.get(*pos)? != end {
            return None;
        }
        *pos += 1;
        if kind == "tuple" && !comma {
            return Some(parts.pop().unwrap_or(Self::Scalar("unit")));
        }
        if kind == "result" && parts.len() == 1 {
            parts.push(Self::Scalar("text"));
        }
        Some(Self::Composite(kind, parts))
    }

    fn instance(&self, graph: &mut Graph, parameters: &[Id]) -> Id {
        match self {
            Self::Opaque => UNKNOWN,
            Self::Inferred => graph.fresh(),
            Self::Parameter(n) => parameters.get(*n).copied().unwrap_or(UNKNOWN),
            Self::Scalar(name) => graph.atom(name),
            Self::Record(name) => graph.term(name, parameters.to_vec()),
            Self::Composite(name, fields) => {
                let parts = fields
                    .iter()
                    .map(|f| f.instance(graph, parameters))
                    .collect();
                graph.term(name, parts)
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Interface {
    pub inputs: Vec<Id>,
    pub output: Id,
    pub definition: Option<(usize, usize)>,
}

struct Header {
    definition: Option<(usize, usize)>,
    variables: usize,
    params: Vec<Shape>,
    output: Shape,
}

#[derive(Default)]
pub(super) struct Types {
    functions: HashMap<String, Header>,
    records: HashMap<String, Vec<String>>,
    pub graph: Graph,
}

impl Types {
    pub fn declare(
        &mut self,
        target: &str,
        item: &[String],
        open: usize,
        method: bool,
        definition: (usize, usize),
    ) {
        if open < 2 {
            return;
        }
        let mut level = 0usize;
        let Some(close) = (open..item.len()).find(|&i| {
            match item[i].as_str() {
                "(" => level += 1,
                ")" => level = level.saturating_sub(1),
                _ => (),
            }
            level == 0
        }) else {
            return;
        };
        let variables = item[2..open]
            .windows(2)
            .filter_map(|words| matches!(words[0].as_str(), "<" | ",").then_some(words[1].as_str()))
            .collect::<Vec<_>>();
        let params = signatures::parameters(item, open, close)
            .into_iter()
            .skip(usize::from(method))
            .map(|param| {
                let words = &item[param.start..param.name];
                let words = if words.first().is_some_and(|s| s == "mut") {
                    &words[1..]
                } else {
                    words
                };
                Shape::read(words, &variables)
            })
            .collect();
        let output = if item[0] == "struct" {
            Shape::Record(item[1].clone())
        } else {
            match &item[close + 1..] {
                [dash, more, words @ ..] if dash == "-" && more == ">" => {
                    Shape::read(words, &variables)
                }
                [] => Shape::Scalar("unit"),
                _ => Shape::Opaque,
            }
        };
        self.functions.insert(
            target.into(),
            Header {
                definition: Some(definition),
                variables: variables.len(),
                params,
                output,
            },
        );
    }

    pub fn record(&mut self, item: &[String], fields: &[String], definition: (usize, usize)) {
        let Some(open) = item.iter().position(|word| word == "(" || word == "{") else {
            return;
        };
        if open < 2 || item[open] != "(" {
            return;
        }
        let name = &item[1];
        self.declare(&format!("rv_{name}"), item, open, false, definition);
        self.records.insert(name.clone(), fields.to_vec());
    }

    pub fn field(&mut self, pos: usize, id: Id, field: &str) -> Id {
        let Some(short) = field.strip_prefix("p_") else {
            return self.graph.tuple_field(pos, id, field);
        };
        let Some((name, parameters)) = self.graph.parts(id) else {
            return UNKNOWN;
        };
        let Some(labels) = self.records.get(name) else {
            return UNKNOWN;
        };
        let Some(index) = labels.iter().position(|label| label == field) else {
            let choices = labels.iter().filter_map(|label| label.strip_prefix("p_"));
            let message = super::spelling::unknown("field", short, choices);
            self.graph.note(pos, "E0609", message);
            return UNKNOWN;
        };
        let Some(shape) = self
            .functions
            .get(&format!("rv_{name}"))
            .and_then(|header| header.params.get(index))
        else {
            return UNKNOWN;
        };
        let parameters = parameters.to_vec();
        shape.instance(&mut self.graph, &parameters)
    }

    // Function types, including aliases, are opaque to the structural
    // checker. A generic result can also be instantiated with a function.
    pub fn may_return_function(&self, target: &str) -> bool {
        self.functions.get(target).is_some_and(|header| {
            matches!(header.output, Shape::Opaque | Shape::Parameter(_))
        })
    }

    pub fn annotation(&mut self, words: &[String]) -> Id {
        Shape::read(words, &[]).instance(&mut self.graph, &[])
    }

    pub fn interface(&mut self, target: &str, site: Option<usize>) -> Interface {
        self.instantiate(target, site, &[])
    }

    pub fn instantiate(&mut self, target: &str, site: Option<usize>, slots: &[Id]) -> Interface {
        let header = self
            .functions
            .get(target)
            .or_else(|| site.and_then(|_| standard::header(target)));
        let Some(header) = header else {
            if let Some(pos) = site {
                if let Some(message) = standard::misspelling(target) {
                    self.graph.note(pos, "E0425", message);
                }
            }
            return Interface::default();
        };
        // A generic body must be valid for every T. Only a call introduces
        // fresh variables. Never bind a declaration to its first use.
        let variables = if site.is_some() {
            (0..header.variables)
                .map(|i| {
                    slots
                        .get(i)
                        .copied()
                        .filter(|id| *id != UNKNOWN)
                        .unwrap_or_else(|| self.graph.fresh())
                })
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let inputs = header
            .params
            .iter()
            .map(|p| p.instance(&mut self.graph, &variables))
            .collect();
        let output = header.output.instance(&mut self.graph, &variables);
        Interface {
            inputs,
            output,
            definition: header.definition,
        }
    }
}
