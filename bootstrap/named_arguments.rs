// SPDX-License-Identifier: GPL-3.0-only
//! A call may start with positional arguments and finish with labels. The
//! argument order is resolved before parsing each value, including callbacks.
use super::super::{ir::Call, modules, spelling};
use super::{Parser, Result};
use super::syntax;
#[cfg(not(rv_scanner))]
use std::fmt::Write;

pub(super) struct Arguments {
    pub(super) call: Call,
    pub(super) setup: String,
    pub(super) omitted: bool,
    pub(super) values: Vec<String>,
}

impl Arguments {
    pub(super) fn render(self, target: &str) -> String {
        #[cfg(rv_scanner)]
        {
            syntax::rv_argument_call(self.setup, target.to_owned(), syntax::RvList::new(self.values), self.omitted, false)
        }
        #[cfg(not(rv_scanner))]
        {
            let prefix = if self.omitted { "__defaults_" } else { "" };
            let call = format!("{prefix}{target}({})", self.values.join(","));
            with_setup(self.setup, call)
        }
    }

    pub(super) fn invoke(self, target: String) -> String {
        #[cfg(rv_scanner)]
        {
            syntax::rv_argument_call(self.setup, target, syntax::RvList::new(self.values), false, true)
        }
        #[cfg(not(rv_scanner))]
        {
            let args = super::tuple_code(self.values);
            with_setup(self.setup, format!("{target}.rv_call({args}).await"))
        }
    }
}

#[cfg(rv_scanner)]
pub(super) use syntax::rv_argument_setup as with_setup;

#[cfg(not(rv_scanner))]
pub(super) fn with_setup(setup: String, call: String) -> String {
    if setup.is_empty() {
        call
    } else {
        format!("{{ {setup}{call} }}")
    }
}

#[cfg(not(rv_scanner))]
fn argument_steps(
    count: usize, order: &[usize], defaults: &[usize], inline_slots: &[usize],
) -> std::result::Result<Vec<(usize, bool, bool)>, usize> {
    let omitted = order.len() < count;
    if defaults.iter().chain(inline_slots).any(|&i| i >= count) {
        return Err(count);
    }
    if !omitted && order.iter().copied().eq(0..count) {
        return Ok(Vec::new());
    }
    use std::collections::HashSet;
    let filled: HashSet<_> = order.iter().copied().collect();
    if filled.len() != order.len() || order.iter().any(|&i| i >= count) {
        return Err(count);
    }
    let optional: HashSet<_> = defaults.iter().copied().collect();
    let deferred: HashSet<_> = inline_slots.iter().copied().collect();
    if omitted {
        if let Some(missing) = (0..count).find(|i| !filled.contains(i) && !optional.contains(i)) {
            return Err(missing);
        }
    }
    Ok(order.iter().map(|&slot| (slot, !deferred.contains(&slot), omitted && optional.contains(&slot))).collect())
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
        let words = parser.words.as_slice();
        let (colon, qualified) = match words {
            [_, mark, next, ..] => (mark == ":", next == ":"),
            _ => (false, false),
        };
        match syntax::rv_argument_form(self.0.is_some(), colon, qualified, || modules::ident(&words[0])) {
            Ok(false) => return Ok(index),
            Ok(true) => {}
            Err(issue) => { parser.take()?; return Err(issue); }
        }
        let name = parser.name()?;
        let signature = parser.declarations.parameter_names(target);
        let names = signature.unwrap_or_default();
        let position = syntax::rv_argument_position(
            signature.map(|items| items.len() as u64),
            || parser.declarations.constructor_fields(target).is_some(),
            |slot| names[slot as usize] == name,
            |slot| self.0.as_ref().map_or((slot as usize) < index, |order| order.contains(&(slot as usize))),
            || name.clone(),
            || spelling::unknown("parameter", &name, names.iter().map(String::as_str)),
        )? as usize;
        self.0.get_or_insert_with(|| (0..index).collect()).push(position);
        // Keep the source locations and let the browser use the very same
        // parameter mapping, including across local-module boundaries.
        #[cfg(browser_frontend)]
        parser.words.labels.push((parser.words.pos - 1, position));
        parser.expect(":")?;
        if let Err(issue) = syntax::rv_argument_value(parser.at(")"), parser.at(","), || name.clone()) {
            parser.take()?;
            return Err(issue);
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
        let defaults = parser.declarations.defaults(target);
        if self.0.is_none() && defaults.is_empty() {
            return Ok(Arguments { call, setup: String::new(), values, omitted: false });
        }
        let names = parser.declarations.parameter_names(target).expect("function signature");
        if values.len() > names.len() {
            // Leave excessive positional arguments to the declaration check.
            return Ok(Arguments { call, setup: String::new(), values, omitted: false });
        }
        let omitted = values.len() < names.len();
        let order = self.0.unwrap_or_else(|| (0..values.len()).collect());
        let missing = |index: usize| {
            syntax::rv_argument_omission(index as u64, |i| names.get(i as usize).cloned())
        };
        #[cfg(rv_scanner)]
        let (setup, sorted) = {
            let slots = |items: &[usize]| syntax::RvList::new(items.iter().map(|&x| x as u64).collect());
            let plan = syntax::rv_argument_plan(
                names.len() as u64, slots(&order), slots(defaults), slots(&self.1),
                syntax::RvList::new(values),
            ).map_err(|index| missing(index as usize))?;
            let values = plan.p_values.into_vec();
            if !plan.p_reordered {
                return Ok(Arguments { call, setup: plan.p_setup, values, omitted });
            }
            (plan.p_setup, values)
        };
        #[cfg(not(rv_scanner))]
        let (setup, sorted) = {
            let mut setup = String::new();
            let steps = argument_steps(names.len(), &order, defaults, &self.1).map_err(missing)?;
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
            (setup, sorted)
        };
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
