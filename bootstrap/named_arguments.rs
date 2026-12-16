// SPDX-License-Identifier: GPL-3.0-only
//! A call may start with positional arguments and finish with labels. The
//! argument order is resolved before parsing each value, including callbacks.
use super::super::{ir::Call, modules, spelling};
use super::{Parser, Result};
use std::fmt::Write;

pub(super) struct Arguments {
    pub(super) call: Call,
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

#[cfg(rv_scanner)]
use super::super::scanner::argument_steps;

#[cfg(not(rv_scanner))]
fn argument_steps(
    count: usize, order: &[usize], defaults: &[usize], inline_slots: &[usize],
) -> std::result::Result<Vec<(usize, bool, bool)>, usize> {
    let omitted = order.len() < count;
    if !omitted && order.iter().copied().eq(0..count) {
        return Ok(Vec::new());
    }
    let mut filled = vec![false; count];
    let mut optional = vec![false; count];
    let mut deferred = vec![false; count];
    for &slot in order { filled[slot] = true; }
    for &slot in defaults { optional[slot] = true; }
    for &slot in inline_slots { deferred[slot] = true; }
    if let Some(missing) = (0..count).find(|&i| !filled[i] && !optional[i]) {
        return Err(missing);
    }
    Ok(order.iter().map(|&slot| (slot, !deferred[slot], omitted && optional[slot])).collect())
}

// Ordinary positional calls do not allocate an order table.
#[derive(Default)]
pub(super) struct Order(Option<Vec<usize>>, Vec<usize>);

impl Order {
    // Keep plain callback names and literals at the call site. A stored
    // function expression, like any other argument, can have side effects.
    pub(super) fn inline_callback(&mut self, position: usize) {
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
            return Err("named arguments need a function declared in RustV source or a standard module operation".into());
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
        call: Call,
    ) -> Result<Arguments> {
        debug_assert_eq!(call.count, values.len());
        let mut setup = String::new();
        let defaults = parser.declarations.defaults(target);
        if self.0.is_none() && defaults.is_empty() {
            return Ok(Arguments { call, setup, values, omitted: false });
        }
        let names = parser.declarations.parameter_names(target).expect("function signature");
        if values.len() > names.len() {
            // Leave excessive positional arguments to the declaration check.
            return Ok(Arguments { call, setup, values, omitted: false });
        }
        let omitted = values.len() < names.len();
        let order = self.0.unwrap_or_else(|| (0..values.len()).collect());
        let steps = argument_steps(names.len(), &order, defaults, &self.1)
            .map_err(|index| format!("missing argument {}", names[index]))?;
        if !omitted && steps.is_empty() {
            return Ok(Arguments { call, setup, values, omitted });
        }
        // Evaluate values in written order, including early exits via ?.
        // Callback expressions are function names or closures. Leave them
        // inline so their parameter types come from the callee.
        let mut sorted = vec!["None".to_owned(); names.len()];
        for ((position, temporary, optional), value) in steps.into_iter().zip(values) {
            let argument = if !temporary {
                value
            } else {
                let local = format!("__arg_{position}");
                write!(setup, "let {local} = {value}; ").unwrap();
                local
            };
            sorted[position] = if optional {
                format!("Some({argument})")
            } else {
                argument
            };
        }
        if let Some(trace) = &mut parser.trace {
            trace.named_arguments(start..parser.words.pos - 1, &order, &setup, &sorted);
        }
        Ok(Arguments {
            call,
            setup,
            values: sorted,
            omitted,
        })
    }
}
