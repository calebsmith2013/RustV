// SPDX-License-Identifier: GPL-3.0-only
//! Resolve argument patterns once the entire file has supplied constraints.
//! During parsing a closure may precede the only call that reveals its type.
use super::super::inference::{root, Graph, Id};
use super::{standard, Model};
#[cfg(not(rv_scanner))]
use {super::super::parser::tuple_code, std::fmt::Write};

struct Pending {
    id: Id,
    patterns: Vec<String>,
    tupled: bool,
    synchronous: bool,
}

#[derive(Default)]
pub(crate) struct Inputs {
    pending: Vec<Pending>,
    resolved: Vec<String>,
}

impl Inputs {
    pub(crate) fn register(
        &mut self,
        id: Id,
        patterns: Vec<String>,
        tupled: bool,
        synchronous: bool,
    ) -> String {
        if patterns.is_empty() {
            return if tupled { "()".into() } else { String::new() };
        }
        let index = self.pending.len();
        self.pending.push(Pending {
            id,
            patterns,
            tupled,
            synchronous,
        });
        // Literal contents are escaped before lowering. Raw NUL cannot occur
        // in an identifier or a rendered string, including a source path.
        format!("\0rv_args{index}\0")
    }

    pub(super) fn resolve(&mut self, model: &Model, graph: &Graph, links: &[Id]) {
        for Pending {
            id,
            patterns,
            tupled,
            synchronous,
        } in self.pending.drain(..)
        {
            let Some(("fn", [args @ .., _])) = graph.parts(id) else {
                unreachable!()
            };
            #[cfg(rv_scanner)]
            {
                use super::super::scanner::{rv_closure_inputs, rv_closure_signature, rv_ClosureShape, RvList};
                let inputs = rv_closure_inputs(
                    RvList::new(args.to_vec()), synchronous, 256, model.catalog().clone(),
                    |id| {
                        let id = root(links, id);
                        let (name, fields) = graph.parts(id)?;
                        Some(rv_ClosureShape {
                            p_root: id, p_name: name.into(), p_count: fields.len() as u64,
                            p_parameter: graph.parameter_name(id).map(str::to_owned),
                        })
                    },
                    |id, i| graph.parts(id).unwrap().1[i as usize],
                    |name| standard::fields(&name).is_some(),
                );
                self.resolved.push(rv_closure_signature(RvList::new(patterns), inputs, tupled));
            }
            #[cfg(not(rv_scanner))]
            {
                let mut budget = 256;
                let inputs = args
                    .iter()
                    .map(|&ty| model.input_hint(graph, links, ty, synchronous, &mut budget))
                    .collect();
                self.resolved.push(signature(patterns, inputs, tupled));
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.resolved.is_empty()
    }

    // A callback can be nested or emitted in named argument order. Walk the
    // generated fragment once and report the cumulative byte shift after
    // each substitution for the source diagnostic table.
    pub(crate) fn apply(&self, text: &mut String, mut offset: impl FnMut(usize, isize)) {
        if self.is_empty() || !text.contains('\0') {
            return;
        }
        let mut next = String::with_capacity(text.len());
        let mut tail = text.as_str();
        while let Some((prefix, rest)) = tail.split_once("\0rv_args") {
            let Some((index, suffix)) = rest.split_once('\0') else {
                break;
            };
            let Some(value) = index
                .parse::<usize>()
                .ok()
                .and_then(|i| self.resolved.get(i))
            else {
                break;
            };
            next.push_str(prefix);
            next.push_str(value);
            tail = suffix;
            let at = text.len() - tail.len();
            offset(at, next.len() as isize - at as isize);
        }
        next.push_str(tail);
        *text = next;
    }
}

#[cfg(not(rv_scanner))]
impl Model {
    fn input_hint(
        &self,
        graph: &Graph,
        links: &[Id],
        ty: Id,
        synchronous: bool,
        budget: &mut usize,
    ) -> String {
        // A tiny alias may expand to billions of nodes. Leave a hole at
        // opaque leaves and at the same finite limit as other inference hints.
        if *budget == 0 {
            return "_".into();
        }
        *budget -= 1;
        let ty = root(links, ty);
        let Some((name, fields)) = graph.parts(ty) else {
            return "_".into();
        };
        if name == "?" || fields.len() > *budget {
            return "_".into();
        }
        let known = if let Some(param) = graph.parameter_name(ty) {
            if param == "Self" {
                param.into()
            } else if param.contains("::") {
                return "_".into();
            } else {
                format!("rv_{param}")
            }
        } else if self.records.contains_key(name) || self.enums.contains(name) {
            format!("rv_{name}")
        } else if name.parse::<u32>().is_ok() {
            return name.to_owned();
        } else if standard::fields(name).is_some() {
            match name.split_once('.') {
                Some(("parquet", item)) => format!("rustv_parquet::{item}"),
                Some(("lantern", item)) => format!("lantern::rv_{item}"),
                Some((module, item)) => format!("rustv_modules::{module}::{item}"),
                _ => return "_".into(),
            }
        } else {
            String::new()
        };
        let parts = fields
            .iter()
            .map(|&id| self.input_hint(graph, links, id, synchronous, budget))
            .collect();
        input(name, known, parts, synchronous)
    }
}

#[cfg(not(rv_scanner))]
fn signature(patterns: Vec<String>, inputs: Vec<String>, tupled: bool) -> String {
    if patterns.len() != inputs.len() {
        return if tupled { tuple_code(patterns) } else { patterns.join(",") };
    }
    if tupled {
        let mut args = tuple_code(patterns);
        if inputs.iter().any(|ty| ty != "_") {
            write!(args, ": {}", tuple_code(inputs)).unwrap();
        }
        return args;
    }
    patterns
        .into_iter()
        .zip(inputs)
        .map(|(mut pattern, input)| {
            if input != "_" {
                write!(pattern, ": {input}").unwrap();
            }
            pattern
        })
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(not(rv_scanner))]
fn input(name: &str, known: String, mut fields: Vec<String>, synchronous: bool) -> String {
    let base = match name {
        "tuple" => return tuple_code(fields),
        "fn" if !fields.is_empty() => {
            let output = fields.pop().unwrap();
            return if synchronous {
                format!(
                    "std::sync::Arc<dyn Fn({}) -> {output} + Send + Sync>",
                    fields.join(",")
                )
            } else {
                format!("RvFunction<{},{output}>", tuple_code(fields))
            };
        }
        "array" => "RvArray",
        "list" => "RvList",
        "box" => "RvBox",
        "option" => "Option",
        "map" => "RvMap",
        "map_key_view" => "RvMapKeys",
        "map_value_view" => "RvMapValues",
        "set" => "RvSet",
        "result" => "std::result::Result",
        _ if !known.is_empty() => &known,
        "int" => "u64",
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "f32" | "f64" | "bool" | "Self" => {
            name
        }
        "text" => "String",
        "unit" => "()",
        "bytes" => "std::sync::Arc<[u8]>",
        "path" => "std::path::PathBuf",
        "model" => "glb::Handle",
        "image" => "Image",
        "Mount" => "RvMount",
        "Space" => "RvSpace",
        _ => "_",
    };
    if fields.is_empty() || base == "_" {
        return base.into();
    }
    format!("{base}<{}>", fields.join(","))
}
