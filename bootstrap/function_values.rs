// SPDX-License-Identifier: GPL-3.0-only
//! A function value owns snapshots. Existing callback parameters may still
//! borrow a caller's locals, so they cannot escape into a stored closure.
use super::super::{inference::Id, semantic_types};
use super::{Binding, ClosureMode, Parser, Result, Scope};
use std::collections::BTreeMap;
use std::fmt::Write;

fn arguments(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("arg{i}")).collect()
}

// Native handlers and host declarations accept a normal async closure.
pub(super) fn native_callback(name: &str, arity: usize) -> String {
    let args = arguments(arity);
    format!("async |{}| p_{name}.rv_invoke({}).await", args.join(","), super::tuple_code(args))
}

impl Parser {
    // A stored function returns a Send future. If it calls its own factory
    // again, inferring the factory's Send bound from that same closure would
    // form a cycle. State the bound on the factory and let Rust check it.
    // Other functions keep their usual inferred auto traits.
    pub(super) fn definition(
        &self, target: &str, signature: &str, entry: &str, output: &str, body: &str,
    ) -> String {
        if !self.synchronous && self.deferred_calls.contains(target) {
            let signature = if signature == "async fn" { "fn" } else { "pub fn" };
            // Keep the declared output as the expected type of a closure
            // or branch in tail position, including a dyn Fn coercion.
            format!("{signature} {entry} -> impl std::future::Future<Output={output}> + Send {{ async move {{ let result: {output} = {body}; result }} }}")
        } else {
            format!("{signature} {entry} -> {output} {body}")
        }
    }

    pub(super) fn move_callback(&self, scope: &Scope, at: usize, name: &str) -> bool {
        !self.synchronous && !scope.in_callback && scope.loop_kind == super::LoopKind::Outside
            && super::syntax::callback_once(self.words.all.clone(), scope.callback_body, at, name)
    }

    pub(super) fn cleanup_captures(&mut self, scope: &Scope, uses: Uses) -> Result<String> {
        Ok(self.captures(scope, uses, ClosureMode::Stored)?.setup)
    }

    fn captures(
        &mut self, scope: &Scope, uses: Uses, mode: ClosureMode,
    ) -> Result<Captures> {
        let mut captures = Captures::default();
        let action = matches!(mode, ClosureMode::Action { .. });
        let implicit = matches!(mode, ClosureMode::Borrowed { writable, .. } if writable || self.synchronous);
        for (name, (pos, write)) in std::mem::take(&mut *uses.borrow_mut()) {
            let Some(binding) = scope.bindings.get(&name) else { continue };
            // A use in a nested closure also counts as a use in its parent.
            scope.access(&name, pos, write);
            if implicit { continue; }
            match binding {
                Binding::Callback { writable: true, .. } if action => {
                    captures.loan(&name, true, scope.reborrow(&name));
                    continue;
                }
                Binding::Immutable | Binding::Mutable | Binding::Lent { .. } if action => {
                    let prefix = if write { "&mut " } else { "&" };
                    captures.loan(&name, write, format!("{prefix}{}", scope.place(&name)));
                    continue;
                }
                Binding::Callback { writable: false, .. }
                    if action || matches!(mode, ClosureMode::Borrowed { .. }) =>
                {
                    if self.move_callback(scope, pos, &name) {
                        write!(captures.setup, "let p_{name} = p_{name}; ").unwrap();
                        continue;
                    }
                    self.shared_callbacks.insert(name.clone());
                }
                Binding::Callback { .. } | Binding::FrozenCallback => {
                    return Err(format!("stored function cannot capture borrowed callback {name}"));
                }
                _ => {}
            }
            write!(captures.setup, "let p_{name} = Clone::clone(&{}); ", scope.place(&name)).unwrap();
            if matches!(mode, ClosureMode::Stored | ClosureMode::Job(_)) {
                write!(captures.each, "let p_{name} = Clone::clone(&p_{name}); ").unwrap();
            }
        }
        Ok(captures)
    }

    fn owned_function(
        &self, params: &[String], body: &str, output: Option<&str>, captures: Captures,
    ) -> String {
        let Captures { setup, each, .. } = captures;
        let result = output.unwrap_or("_");
        if self.synchronous {
            let args = params.join(",");
            return format!("{{ {setup}std::sync::Arc::new(move |{args}| -> {result} {body}) }}");
        }
        // Each call owns a snapshot. Leave coercion to the expected type
        // so a record argument's fields are known while checking the body.
        let args = super::tuple_code(params.to_vec());
        let future = format!("std::pin::Pin<Box<dyn std::future::Future<Output={result}> + Send>>");
        format!("{{ {setup}RvFunction(std::sync::Arc::new(move |{args}| -> {future} {{ {each}Box::pin(async move {body}) }})) }}")
    }

    pub(super) fn stored_reference(
        &mut self, first: usize, target: String, suffix: &str, slots: &[Id],
    ) -> Result<String> {
        if self.freestanding {
            return Err("a stored function needs an allocator. Pass the function directly to a callback parameter".into());
        }
        self.runtime_use(&target)?;
        let local = self.declarations.is_function(&target);
        let (arity, callbacks) = if local {
            self.deferred_calls.insert(target.clone());
            (self.declarations.parameter_names(&target).unwrap().len(), &[][..])
        } else {
            semantic_types::reference_layout(&target)?
        };
        let ty = self.declarations.typing.function_reference(&target, first, self.words.pos, slots);
        let mut params = arguments(arity);
        let mut args = params.clone();
        let mut inputs = vec![String::from("_"); arity];
        for (i, param) in params.iter_mut().enumerate() {
            let declared = self.declarations.callback_slot(&target, i);
            let slot = declared.map(|slot| slot.arity)
                .or_else(|| callbacks.iter().find(|(index, _)| *index == i).map(|(_, n)| *n));
            if let Some(n) = slot {
                let names = (0..n).map(|j| format!("item{j}")).collect::<Vec<_>>();
                let items = names.join(",");
                let types = vec![String::from("_"); n];
                if self.synchronous {
                    args[i] = format!("move |{items}| {param}({items})");
                    write!(param, ": std::sync::Arc<dyn Fn({}) -> _ + Send + Sync>", types.join(",")).unwrap();
                } else {
                    inputs[i] = format!("RvFunction<{},_>", super::tuple_code(types));
                    if !declared.is_some_and(|slot| slot.writable) {
                        args[i] = format!("move |{items}| {param}.rv_call({})", super::tuple_code(names));
                    }
                }
            }
        }
        let call = if Self::uses_site(&target) {
            self.site_value(first, &args)
        } else {
            format!("{target}{suffix}({})", args.join(","))
        };
        // Use the callee's future directly. A second async block forces
        // the backend to prove Send across borrowed callback lifetimes.
        if !self.synchronous {
            let params = super::tuple_code(params);
            let inputs = super::tuple_code(inputs);
            return Ok(format!("{{ let callback: RvFunction<{inputs},_> = RvFunction(std::sync::Arc::new(move |{params}| Box::pin({call}))); callback }}"));
        }
        let params = params.join(",");
        let value = format!("std::sync::Arc::new(move |{params}| -> _ {{ {call} }})");
        if self.standard.contains("engine") {
            // Canvas and Input borrow their host for just one call. Name
            // those types in Fn so each invocation gets fresh lifetimes.
            let graph = &self.declarations.typing.graph;
            if let Some(("fn", types)) = graph.parts(ty) {
                for (input, &slot) in inputs.iter_mut().zip(types) {
                    *input = match graph.parts(slot) {
                        Some(("engine.Canvas", _)) => "rustv_modules::engine::Canvas",
                        Some(("engine.Input", _)) => "rustv_modules::engine::Input",
                        _ => "_",
                    }.into();
                }
            }
        }
        let inputs = inputs.join(",");
        // A typed binding keeps the inferred output available for field
        // access, even when the caller gave no annotation. A cast to the
        // same trait object leaves the result unresolved until too late.
        Ok(format!("{{ let callback: std::sync::Arc<dyn Fn({inputs}) -> _ + Send + Sync> = {value}; callback }}"))
    }

    pub(super) fn stored_argument(&self, scope: &Scope) -> bool {
        let Some(name) = self.words.as_slice().first() else { return false };
        let binding = scope.bindings.get(name);
        let local = matches!(binding, Some(Binding::Immutable | Binding::Mutable | Binding::Lent { .. }));
        let target = format!("rv_{name}");
        let declared = self.declarations.is_function(&target);
        let factory = binding.is_some() || name == "option_unwrap_or"
            || (declared && self.declarations.typing.may_return_function(&target));
        super::syntax::callback_value(self.words.all.clone(), self.words.pos, local, declared, factory)
    }

    pub(super) fn forward_value(&mut self, scope: &Scope, arity: usize) -> Result<String> {
        let value = self.expression(scope, 0)?;
        let names = arguments(arity);
        let args = names.join(",");
        let call = if self.synchronous { format!("__stored({args})") }
            else { format!("__stored.rv_call({})", super::tuple_code(names)) };
        Ok(format!("{{ let __stored = {value}; move |{args}| {call} }}"))
    }

    pub(super) fn invoke_value(&mut self, first: usize, value: &str, scope: &Scope) -> Result<String> {
        let ty = self.expression_type(scope, first);
        let signature = self.declarations.typing.callable(first, ty);
        let target = format!("({value})");
        let arguments = self.arguments_for(&target, scope, first, signature)?;
        self.declarations.typing.graph.call(first, ty, arguments.values.len());
        if self.synchronous { return Ok(arguments.render(&target)); }
        let args = super::tuple_code(arguments.values);
        Ok(super::named_arguments::with_setup(arguments.setup, format!("{target}.rv_call({args}).await")))
    }
}

#[derive(Default)]
struct Captures {
    setup: String,
    each: String,
    states: String,
    args: String,
}

impl Captures {
    fn loan(&mut self, name: &str, writable: bool, value: String) {
        let kind = if writable { "mut" } else { "" };
        write!(self.args, "p_{name},").unwrap();
        write!(self.states, "p_{name}[{kind}]={value},").unwrap();
    }
}

// All blocks in one closure contribute their first use and any writes.
// Recording resolved names avoids treating field labels as captures.
pub(super) type Uses = std::rc::Rc<std::cell::RefCell<BTreeMap<String, (usize, bool)>>>;

impl Scope {
    pub(super) fn begin_capture(&mut self, mode: ClosureMode, writable: bool) -> Uses {
        let uses = Uses::default();
        self.uses = Some(uses.clone());
        if matches!(mode, ClosureMode::Action { .. }) {
            self.action = true;
            for binding in self.bindings.values_mut() {
                *binding = match *binding {
                    Binding::Mutable => Binding::Lent { writable: true },
                    Binding::Immutable => Binding::Lent { writable: false },
                    other => other,
                };
            }
        } else if !writable {
            for binding in self.bindings.values_mut() {
                *binding = match *binding {
                    Binding::Mutable | Binding::Lent { .. } => Binding::Immutable,
                    Binding::Callback { writable: true, .. } => Binding::FrozenCallback,
                    other => other,
                };
            }
        }
        uses
    }

    pub(super) fn record(&self, name: &str, pos: usize) {
        self.access(name, pos, false);
    }

    pub(super) fn access(&self, name: &str, pos: usize, write: bool) {
        if let Some(uses) = &self.uses {
            let mut uses = uses.borrow_mut();
            if let Some((_, changed)) = uses.get_mut(name) {
                *changed |= write;
            } else {
                uses.insert(name.into(), (pos, write));
            }
        }
    }

    pub(super) fn place(&self, name: &str) -> String {
        self.place_with_capacity(name, 0)
    }

    pub(super) fn place_with_capacity(&self, name: &str, extra: usize) -> String {
        let lent = self.action && matches!(self.bindings.get(name), Some(Binding::Lent { .. }));
        let mut value = String::with_capacity(name.len() + extra + if lent { 5 } else { 2 });
        value.push_str(if lent { "(*p_" } else { "p_" });
        value.push_str(name);
        if lent { value.push(')'); }
        value
    }

    pub(super) fn reborrow(&self, name: &str) -> String {
        if self.action { format!("&mut *p_{name}") } else { format!("&mut p_{name}") }
    }
}

impl Parser {
    pub(super) fn finish_closure(
        &mut self, scope: &Scope, uses: Uses, mode: ClosureMode, params: Vec<String>,
        result: Option<String>, body: String,
    ) -> Result<String> {
        let captures = self.captures(scope, uses, mode)?;
        if matches!(mode, ClosureMode::Stored) {
            return Ok(self.owned_function(&params, &body, result.as_deref(), captures));
        }
        let annotation = result.as_ref().map_or_else(String::new, |ty| format!(" -> {ty}"));
        if let ClosureMode::Action { expected, .. } = mode {
            return Ok(self.action_closure(captures, expected, params, &annotation, &body));
        }
        let args = params.join(",");
        let Captures { setup, each, .. } = captures;
        if matches!(mode, ClosureMode::Job(_)) {
            // Jobs own fresh copies. Keep the concrete future type so a
            // worker can spawn it without allocating a second future.
            let body = match result {
                Some(ty) => format!("{{ let output: {ty} = {body}; output }}"),
                None => body,
            };
            return Ok(format!("{{ {setup}move |{args}| {{ {each}async move {body} }} }}"));
        }
        if !setup.is_empty() {
            return Ok(format!("{{ {setup}async move |{args}|{annotation} {body} }}"));
        }
        let prefix = if self.synchronous { "" } else { "async " };
        Ok(format!("{prefix}|{args}|{annotation} {body}"))
    }

    pub(super) fn action_argument(
        &mut self, scope: &Scope, arity: usize, stored: bool, expected: Id,
    ) -> Result<String> {
        if self.at("|") || self.at("||") {
            return self.closure(scope, ClosureMode::Action { arity, expected });
        }
        let reborrow = matches!(self.words.as_slice().first().and_then(|name| scope.bindings.get(name)),
            Some(Binding::Callback { writable: true, .. }));
        if stored { return self.expression(scope, 0); }
        let callback = self.callback_argument(scope, arity, true, true, true)?;
        if reborrow { return Ok(callback); }
        let args = arguments(arity);
        let values = args.join(",");
        let pattern = super::tuple_code(args);
        Ok(format!("{{ let action = {callback}; RvDirect(async move |{pattern}| action({values}).await) }}"))
    }

    fn action_closure(
        &mut self, captures: Captures, expected: Id, params: Vec<String>, annotation: &str, body: &str,
    ) -> String {
        let mut pattern = super::tuple_code(params);
        let items = self.declarations.typing.callback_inputs(expected);
        if items.iter().any(|ty| ty != "_") {
            write!(pattern, ": {}", super::tuple_code(items)).unwrap();
        }
        let Captures { setup, states, args, .. } = captures;
        let call = format!("async move |{args}{pattern}|{annotation} {body}");
        if states.is_empty() {
            format!("{{ {setup}RvDirect({call}) }}")
        } else {
            format!("{{ {setup}rv_borrow!({states}=>{call}) }}")
        }
    }
}
