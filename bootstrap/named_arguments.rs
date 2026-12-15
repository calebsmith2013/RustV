// SPDX-License-Identifier: GPL-3.0-only
//! A call may start with positional arguments and finish with labels. The
//! argument order is resolved before parsing each value, including callbacks.
use super::super::{modules, spelling};
use super::{Parser, Result};
use std::fmt::Write;

pub(super) struct Arguments {
    pub(super) setup: String,
    pub(super) omitted: bool,
    pub(super) values: Vec<String>,
}

impl Arguments {
    pub(super) fn render(self, target: &str) -> String {
        let prefix = if self.omitted { "__defaults_" } else { "" };
        let call = format!("{prefix}{target}({})", self.values.join(","));
        with_setup(self.setup, call)
    }
}

pub(super) fn with_setup(setup: String, call: String) -> String {
    if setup.is_empty() {
        call
    } else {
        format!("{{ {setup}{call} }}")
    }
}

// Ordinary positional calls do not allocate an order table.
#[derive(Default)]
pub(super) struct Order(Option<Vec<usize>>, Vec<usize>);

impl Order {
    // A callback made from an owned function expression can have side
    // effects. Evaluate it alongside the other arguments in written order.
    pub(super) fn evaluate(&mut self, position: usize) {
        self.1.push(position);
    }

    pub(super) fn parameter(
        &mut self,
        parser: &mut Parser,
        target: &str,
        index: usize,
    ) -> Result<usize> {
        let label = matches!(parser.words.as_slice(), [name, mark, next, ..]
            if modules::ident(name) && mark == ":" && next != ":");
        if !label {
            if self.0.is_some() {
                parser.take()?;
                return Err("positional arguments must come before named arguments".into());
            }
            return Ok(index);
        }
        let name = parser.name()?;
        let Some(names) = parser.declarations.parameter_names(target) else {
            if parser.declarations.constructor_fields(target).is_some() {
                return Err("use Record::{ field: value } for named record fields".into());
            }
            return Err("named arguments need a function declared in RustV source".into());
        };
        let Some(position) = names.iter().position(|item| item == &name) else {
            return Err(spelling::unknown(
                "parameter",
                &name,
                names.iter().map(String::as_str),
            ));
        };
        let order = self.0.get_or_insert_with(|| (0..index).collect());
        if order.contains(&position) {
            return Err(format!("argument {name} was supplied more than once"));
        }
        order.push(position);
        // Keep the source locations and let the browser use the very same
        // parameter mapping, including across local-module boundaries.
        #[cfg(browser_frontend)]
        parser.words.labels.push((parser.words.pos - 1, position));
        parser.expect(":")?;
        if parser.at(")") || parser.at(",") {
            parser.take()?;
            return Err(format!("expected a value for argument {name}"));
        }
        Ok(position)
    }

    pub(super) fn finish(
        self,
        parser: &mut Parser,
        start: usize,
        target: &str,
        values: Vec<String>,
    ) -> Result<Arguments> {
        let mut setup = String::new();
        let defaults = parser.declarations.defaults(target);
        if self.0.is_none() && defaults.is_empty() {
            return Ok(Arguments { setup, values, omitted: false });
        }
        let names = parser.declarations.parameter_names(target).expect("function signature");
        if values.len() > names.len() {
            // Leave excessive positional arguments to the declaration check.
            return Ok(Arguments { setup, values, omitted: false });
        }
        let omitted = values.len() < names.len();
        let order = self.0.unwrap_or_else(|| (0..values.len()).collect());
        for (index, name) in names.iter().enumerate() {
            if !order.contains(&index) && !defaults.contains(&index) {
                return Err(format!("missing argument {name}"));
            }
        }
        if !omitted && order.iter().copied().eq(0..values.len()) {
            return Ok(Arguments { setup, values, omitted });
        }
        // Evaluate values in written order, including early exits via ?.
        // Callback expressions are function names or closures. Leave them
        // inline so their parameter types come from the callee.
        let mut sorted = vec!["None".to_owned(); names.len()];
        for (&position, value) in order.iter().zip(values) {
            let argument = if parser
                .declarations
                .callback_slot(target, position)
                .is_some() && !self.1.contains(&position)
            {
                value
            } else {
                let local = format!("__arg_{position}");
                write!(setup, "let {local} = {value}; ").unwrap();
                local
            };
            sorted[position] = if omitted && defaults.contains(&position) {
                format!("Some({argument})")
            } else {
                argument
            };
        }
        if let Some(trace) = &mut parser.trace {
            trace.named_arguments(start..parser.words.pos - 1, &order, &setup, &sorted);
        }
        Ok(Arguments {
            setup,
            values: sorted,
            omitted,
        })
    }
}
