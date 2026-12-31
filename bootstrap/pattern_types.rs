// SPDX-License-Identifier: GPL-3.0-only
//! A pattern describes the same type as its input. Give each component a
//! slot so the constraints also work when a callback's input is known later.
use super::{Case, Id, Parser, Scope};

impl Case {
    #[cfg(rv_scanner)]
    pub(super) fn bind_types(&self, parser: &mut Parser, scope: &mut Scope, pos: usize, input: Id) {
        use super::syntax::{rv_binding_types, rv_BindingSlots as Slots, rv_BindingType as Step, RvList};
        let types = &mut parser.declarations.typing;
        let empty = Slots(0, RvList::new(Vec::new()), RvList::new(Vec::new()));
        rv_binding_types(self.match_tree(), input, |step| {
            let output = match step {
                Step::v_Fresh => types.graph.fresh(),
                Step::v_Atom(name) => types.graph.atom(&name),
                Step::v_Term(name, fields) => types.graph.term(&name, fields.as_slice()),
                Step::v_Local(name, value) => scope.bindings.infer(&name, value),
                Step::v_Expect(expected, actual) => {
                    types.graph.expect(pos, expected, actual);
                    return empty.clone();
                }
                Step::v_Signature(tag, named) => {
                    let signature = types.interface(&tag, Some(pos));
                    let labels = if named {
                        types.constructor_fields(&tag).unwrap_or_default().to_vec()
                    } else {
                        Vec::new()
                    };
                    return Slots(signature.output, RvList::new(signature.inputs), RvList::new(labels));
                }
            };
            Slots(output, empty.p_inputs.clone(), empty.p_labels.clone())
        });
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn bind_types(&self, parser: &mut Parser, scope: &mut Scope, pos: usize, input: Id) {
        let types = &mut parser.declarations.typing;
        let graph = &mut types.graph;
        match self {
            Self::Any | Self::Bool(_) | Self::Text(_) | Self::Unit(_) => {}
            Self::Integer { width, .. } => {
                let expected = graph.atom(width.name);
                graph.expect(pos, input, expected);
            }
            Self::Binding(name) | Self::Capture(name, _) => {
                // Alternatives share one binding. A shadowed name has already
                // been removed from the success scope by its caller.
                let binding = scope.bindings.infer(name, input);
                graph.expect(pos, binding, input);
                if let Self::Capture(_, nested) = self {
                    nested.bind_types(parser, scope, pos, input);
                }
            }
            Self::Tuple(items) if items.is_empty() => {
                let unit = graph.atom("unit");
                graph.expect(pos, input, unit);
            }
            Self::Tuple(items) => {
                let fields: Vec<_> = items.iter().map(|_| graph.fresh()).collect();
                let tuple = graph.term("tuple", &fields);
                graph.expect(pos, input, tuple);
                for (item, field) in items.iter().zip(fields) {
                    item.bind_types(parser, scope, pos, field);
                }
            }
            Self::List(pattern) => {
                let element = graph.fresh();
                let list = graph.term("list", [element]);
                graph.expect(pos, input, list);
                if let Some(name) = pattern.rest.as_ref().filter(|name| *name != "_") {
                    let binding = scope.bindings.infer(name, list);
                    graph.expect(pos, binding, list);
                }
                for item in pattern.before.iter().chain(&pattern.after) {
                    item.bind_types(parser, scope, pos, element);
                }
            }
            Self::Positional(tag, items) => {
                let (output, fields) = match tag.as_str() {
                    "Option::Some" => {
                        let item = graph.fresh();
                        (graph.term("option", [item]), vec![item])
                    }
                    "Result::Ok" | "Result::Err" => {
                        let value = graph.fresh();
                        let error = graph.fresh();
                        let field = if tag == "Result::Ok" { value } else { error };
                        (graph.term("result", [value, error]), vec![field])
                    }
                    _ => {
                        let signature = types.interface(tag, Some(pos));
                        (signature.output, signature.inputs)
                    }
                };
                types.graph.expect(pos, input, output);
                for (item, field) in items.iter().zip(fields) {
                    item.bind_types(parser, scope, pos, field);
                }
            }
            Self::Named(tag, items, _) => {
                let signature = types.interface(tag, Some(pos));
                types.graph.expect(pos, input, signature.output);
                let Some(labels) = types.constructor_fields(tag) else {
                    return;
                };
                // Match by source label, irrespective of pattern field order.
                let fields: Vec<_> = labels
                    .iter()
                    .zip(signature.inputs)
                    .filter_map(|(label, field)| {
                        Some((items.get(label.strip_prefix("p_")?)?, field))
                    })
                    .collect();
                for (item, field) in fields {
                    item.bind_types(parser, scope, pos, field);
                }
            }
        }
    }
}
