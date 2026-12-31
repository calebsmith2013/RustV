// SPDX-License-Identifier: GPL-3.0-only
//! A function value owns snapshots. Existing callback parameters may still
//! borrow a caller's locals, so they cannot escape into a stored closure.
use super::super::{inference::Id, semantic_types};
use super::{Binding, ClosureMode, Parser, Result, Scope};
#[cfg(not(rv_scanner))]
use std::collections::BTreeMap;
#[cfg(not(rv_scanner))]
use std::fmt::Write;

use super::syntax;

#[cfg(rv_scanner)]
pub(super) fn callable_source(scope: &Scope, name: &str) -> syntax::rv_CallableSource {
    syntax::rv_callable_source(scope.bindings.get(name).copied())
}

#[cfg(not(rv_scanner))]
pub(super) fn callable_source(scope: &Scope, name: &str) -> syntax::rv_CallableSource {
    use syntax::rv_CallableSource::*;
    match scope.bindings.get(name) {
        None => v_Named,
        Some(Binding::v_Immutable | Binding::v_Mutable | Binding::v_Lent(_)) => v_Local,
        Some(Binding::v_LocalList(_)) => v_LocalList,
        Some(Binding::v_Callback(_, false)) => v_Callback,
        Some(Binding::v_Callback(_, true)) => v_Writable,
        Some(Binding::v_FrozenCallback) => v_Frozen,
    }
}

#[cfg(rv_scanner)]
pub(super) fn closure_style(mode: ClosureMode) -> syntax::rv_ClosureStyle {
    use syntax::rv_ClosureStyle as Style;
    match mode {
        ClosureMode::Stored => Style::v_Stored,
        ClosureMode::Action { .. } => Style::v_Action,
        ClosureMode::Job(_) => Style::v_Job,
        ClosureMode::Borrowed { .. } => Style::v_Borrowed,
    }
}

#[cfg(not(rv_scanner))]
fn arguments(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("arg{i}")).collect()
}

// Independent seed for compiler/closure_types.rv.
#[cfg(not(rv_scanner))]
fn reference_arguments(
    count: usize, slots: &[super::super::signatures::CallbackSlot], synchronous: bool, stored: bool,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut params = arguments(count);
    let mut args = params.clone();
    let mut inputs = vec![String::from("_"); count];
    for slot in slots {
        let index = slot.position;
        if index >= count { continue; }
        let names = (0..slot.arity).map(|j| format!("item{j}")).collect::<Vec<_>>();
        let items = names.join(",");
        let types = vec![String::from("_"); slot.arity];
        let param = &mut params[index];
        if synchronous {
            args[index] = format!("move |{items}| {param}({items})");
            write!(param, ": std::sync::Arc<dyn Fn({}) -> _ + Send + Sync>", types.join(",")).unwrap();
        } else {
            inputs[index] = format!("RvFunction<{},_>", super::tuple_code(types));
            if !slot.writable {
                args[index] = format!("move |{items}| {param}.rv_call({})", super::tuple_code(names));
            }
            if !stored { write!(param, ": {}", inputs[index]).unwrap(); }
        }
    }
    (params, args, inputs)
}

// Native handlers and host declarations accept a normal async closure.
#[cfg(not(rv_scanner))]
pub(super) fn native_callback(name: &str, arity: usize) -> String {
    let args = arguments(arity);
    format!("async |{}| p_{name}.rv_invoke({}).await", args.join(","), super::tuple_code(args))
}

#[cfg(rv_scanner)]
pub(super) fn send_definition(signature: &str, entry: &str, output: &str, body: Option<&str>) -> String {
    super::syntax::rv_send_definition(
        signature.to_owned(), entry.to_owned(), output.to_owned(), body.map(str::to_owned),
    )
}

#[cfg(not(rv_scanner))]
// Name the guarantee for trait methods and recursive factories. An
// async fn alone leaves it unknown for a generic receiver.
pub(super) fn send_definition(signature: &str, entry: &str, output: &str, body: Option<&str>) -> String {
    let signature = if signature == "async fn" { "fn" } else { "pub fn" };
    let header = format!("{signature} {entry} -> impl std::future::Future<Output={output}> + Send");
    // Keep the declared output as the expected type of a closure
    // or branch in tail position, including a dyn Fn coercion.
    match body {
        None => format!("{header};\n"),
        Some(body) => format!("{header} {{ async move {{ let result: {output} = {body}; result }} }}"),
    }
}

impl Parser {
    // A stored function returns a Send future. If it calls its own factory
    // again, inferring the factory's Send bound from that same closure would
    // form a cycle. State the bound on the factory and let Rust check it.
    // Other functions keep their usual inferred auto traits.
    #[cfg(not(rv_scanner))]
    fn definition(
        &self, target: &str, signature: &str, entry: &str, output: &str, body: &str,
    ) -> String {
        if !self.synchronous && self.deferred_calls.contains(target) {
            send_definition(signature, entry, output, Some(body))
        } else {
            format!("{signature} {entry} -> {output} {body}")
        }
    }

    // A local call within a cycle reuses the original callbacks. Keep
    // the original by-value entry for native callers, spawn and references.
    // The internal entry can also forward to itself or a peer without
    // adding another generic reference or closure to the future type.
    #[cfg(rv_scanner)]
    pub(super) fn callback_definition(
        &mut self, target: &str, signature: &str, entry: &str, output: &str,
        body: String, types: &str, params: &[String],
    ) -> Result<String> {
        let (export, code) = syntax::rv_callback_definition(
            signature.to_owned(), entry.to_owned(), output.to_owned(), body, types.to_owned(),
            self.synchronous, self.deferred_calls.contains(target),
            || self.declarations.callback_body(target), params.len() as u64,
            |i| {
                let index = i as usize;
                let callback = self.declarations.callback_slot(target, index).map(|slot| slot.writable);
                (params[index].clone(), callback)
            },
        )?;
        self.exports.extend(export);
        Ok(code)
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn callback_definition(
        &mut self, target: &str, signature: &str, entry: &str, output: &str,
        body: String, types: &str, params: &[String],
    ) -> Result<String> {
        if self.synchronous || !self.declarations.callback_body(target) {
            return Ok(self.definition(target, signature, entry, output, &body));
        }
        let (header, _) = entry.split_once('(').unwrap();
        let name = header.split('<').next().unwrap();
        let (export, wrapper, inner, pass) = {
            let mut inputs = Vec::new();
            let mut outer_params = Vec::new();
            let mut args = Vec::new();
            for (i, param) in params.iter().enumerate() {
                let (binding, ty) = param.split_once(": ").unwrap();
                let name = binding.strip_prefix("mut ").unwrap_or(binding);
                if let Some(slot) = self.declarations.callback_slot(target, i) {
                    outer_params.push(if slot.writable { format!("mut {name}: {ty}") } else { param.clone() });
                    let (input, arg) = super::syntax::rv_relay_parameter(
                        name.to_owned(), ty.to_owned(), slot.writable,
                    );
                    inputs.push(input);
                    args.push(arg);
                } else {
                    // Ordinary arguments are only moved in the wrapper. A
                    // mutable callback is the one parameter borrowed there.
                    outer_params.push(param.strip_prefix("mut ").unwrap_or(param).to_owned());
                    inputs.push(param.clone());
                    args.push(name.to_owned());
                }
            }
            let inner = format!("__relay_{header}({})", inputs.join(","));
            let pass = format!("{{ __relay_{name}{types}({}).await }}", args.join(","));
            let wrapper = format!("{header}({})", outer_params.join(","));
            (format!("__relay_{name}"), wrapper, inner, pass)
        };
        self.exports.push(export);
        let outer = self.definition(target, signature, &wrapper, output, &pass);
        let code = self.definition(target, signature, &inner, output, &body);
        Ok(format!("{outer}\n#[doc(hidden)] {code}"))
    }

    #[cfg(rv_scanner)]
    pub(super) fn move_callback(&self, scope: &Scope, at: usize, name: &str) -> bool {
        syntax::rv_move_callback(
            syntax::shared_tokens(self.words.all.clone()), scope.callback_body as u64, at as u64, name.into(),
            scope.callback_refs, self.synchronous, scope.in_callback, scope.loop_kind != super::LoopKind::Outside,
        )
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn move_callback(&self, scope: &Scope, at: usize, name: &str) -> bool {
        if scope.callback_refs { return false; }
        !self.synchronous && !scope.in_callback && scope.loop_kind == super::LoopKind::Outside
            && super::syntax::callback_once(self.words.all.clone(), scope.callback_body, at, name)
    }

    pub(super) fn cleanup_captures(&mut self, scope: &Scope, uses: Uses) -> Result<String> {
        let captures = self.captures(scope, uses, ClosureMode::Stored, false)?;
        #[cfg(rv_scanner)]
        { Ok(captures.p_setup) }
        #[cfg(not(rv_scanner))]
        { Ok(captures.setup) }
    }

    #[cfg(rv_scanner)]
    fn captures(
        &mut self, scope: &Scope, uses: Uses, mode: ClosureMode, escaping: bool,
    ) -> Result<syntax::rv_ClosureParts> {
        let site = syntax::rv_CaptureContext {
            p_style: closure_style(mode),
            p_writable: matches!(mode, ClosureMode::Borrowed { writable: true, .. }),
            p_synchronous: self.synchronous,
            p_escaping: escaping,
            p_action: scope.action,
            p_refs: scope.callback_refs,
            p_nested: scope.in_callback,
            p_repeated: scope.loop_kind != super::LoopKind::Outside,
            p_body: scope.callback_body as u64,
        };
        let uses = uses.borrow_mut().take().unwrap_or_else(syntax::RvMap::new);
        let result = syntax::rv_resolve_captures(
            site, syntax::shared_tokens(self.words.all.clone()), scope.bindings.table(), uses,
            |name, at, write, bound| {
                scope.access(&name, at as usize, write);
                if let Some(ty) = bound {
                    self.declarations.typing.graph.bound(at as usize, ty, "send", None);
                }
            },
        )?;
        self.shared_callbacks.extend(result.p_shared.into_vec());
        Ok(result.p_parts)
    }

    #[cfg(not(rv_scanner))]
    fn captures(
        &mut self, scope: &Scope, uses: Uses, mode: ClosureMode, escaping: bool,
    ) -> Result<Captures> {
        let mut captures = Captures::default();
        let action = matches!(mode, ClosureMode::Action { .. });
        let implicit = matches!(mode, ClosureMode::Borrowed { writable, .. } if writable || self.synchronous);
        for (name, (pos, write)) in std::mem::take(&mut *uses.borrow_mut()) {
            let Some(binding) = scope.bindings.get(&name) else { continue };
            // A use in a nested closure also counts as a use in its parent.
            scope.access(&name, pos, write);
            if implicit { continue; }
            if escaping && matches!(mode, ClosureMode::Stored | ClosureMode::Job(_)) {
                if let Some(&ty) = scope.bindings.ty(&name) {
                    self.declarations.typing.graph.bound(pos, ty, "send", None);
                }
            }
            match binding {
                Binding::v_Callback(_, true) if action => {
                    captures.loan(&name, true, scope.reborrow(&name));
                    continue;
                }
                Binding::v_Immutable | Binding::v_Mutable | Binding::v_Lent(_) if action => {
                    let prefix = if write { "&mut " } else { "&" };
                    captures.loan(&name, write, format!("{prefix}{}", scope.place(&name)));
                    continue;
                }
                Binding::v_Callback(_, false)
                    if action || matches!(mode, ClosureMode::Borrowed { .. }) =>
                {
                    if self.move_callback(scope, pos, &name) {
                        write!(captures.setup, "let p_{name} = p_{name}; ").unwrap();
                        continue;
                    }
                    if !scope.callback_refs { self.shared_callbacks.insert(name.clone()); }
                }
                Binding::v_Callback(..) | Binding::v_FrozenCallback => {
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

    #[cfg(not(rv_scanner))]
    fn owned_function(
        &self, args: &str, body: &str, output: Option<&str>, captures: Captures,
    ) -> String {
        let Captures { setup, each, .. } = captures;
        let result = output.unwrap_or("_");
        if self.synchronous {
            return format!("{{ {setup}std::sync::Arc::new(move |{args}| -> {result} {body}) }}");
        }
        let future = format!("std::pin::Pin<Box<dyn std::future::Future<Output={result}> + Send>>");
        format!("{{ {setup}RvFunction(std::sync::Arc::new(move |{args}| -> {future} {{ {each}Box::pin(async move {body}) }})) }}")
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn direct_reference(&self, target: String, suffix: &str, arity: usize) -> String {
        let callbacks = self.declarations.reference_slots(&target);
        // The normal arity diagnostic owns malformed calls.
        if callbacks.is_empty() || callbacks.iter().any(|s| s.position >= arity) {
            return target + suffix;
        }
        let (params, args, _) = reference_arguments(arity, &callbacks, self.synchronous, false);
        format!("|{}| {target}{suffix}({})", params.join(","), args.join(","))
    }

    pub(super) fn stored_reference(
        &mut self, first: usize, target: String, suffix: &str, slots: &[Id],
    ) -> Result<String> {
        if self.freestanding {
            return Err("a stored function needs an allocator. Pass the function directly to a callback parameter".into());
        }
        self.runtime_use(&target)?;
        let local = self.declarations.is_function(&target);
        let arity = if local {
            self.deferred_calls.insert(target.clone());
            self.declarations.parameter_names(&target).unwrap().len()
        } else {
            semantic_types::reference_layout(&target)?.0
        };
        let ty = self.declarations.typing.function_reference(&target, first, self.words.pos, slots);
        #[cfg(rv_scanner)]
        for input in syntax::rv_stored_requirements(self.synchronous, || {
            self.declarations.typing.graph.callable_parts(ty)
        }).into_vec() {
            self.declarations.typing.graph.bound(first, input, "send", None);
        }
        #[cfg(not(rv_scanner))]
        if !self.synchronous {
            let graph = &mut self.declarations.typing.graph;
            if let Some(("fn", [args @ .., _])) = graph.parts(ty) {
                for input in args.to_vec() {
                    graph.bound(first, input, "send", None);
                }
            }
        }
        let callbacks = self.declarations.reference_slots(&target);
        #[cfg(rv_scanner)]
        {
            let site = syntax::rv_error_target(target.clone()).then(|| self.error_site(first));
            let graph = &self.declarations.typing.graph;
            let types = if self.synchronous && self.standard.contains("engine") {
                graph.parts(ty).and_then(|(kind, types)| (kind == "fn").then_some(types))
            } else {
                None
            };
            Ok(syntax::rv_stored_function(
                target + suffix, arity as u64, syntax::reference_slots(&callbacks), self.synchronous, site,
                |i| types.and_then(|slots| slots.get(i as usize))
                    .and_then(|&slot| graph.parts(slot)).map(|(name, _)| name.to_owned()).unwrap_or_default(),
            ))
        }
        #[cfg(not(rv_scanner))]
        {
            let (params, args, mut inputs) = reference_arguments(arity, &callbacks, self.synchronous, true);
            let call = if syntax::rv_error_target(target.clone()) {
                syntax::rv_error_value(self.error_site(first), args.join(","), self.synchronous)
            } else {
                format!("{target}{suffix}({})", args.join(","))
            };
            if self.synchronous && self.standard.contains("engine") {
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
            // Use the callee's future directly. A second async block forces
            // the backend to prove Send across borrowed callback lifetimes.
            if !self.synchronous {
                let params = super::tuple_code(params);
                let inputs = super::tuple_code(inputs);
                return Ok(format!("{{ let callback: RvFunction<{inputs},_> = RvFunction(std::sync::Arc::new(move |{params}| Box::pin({call}))); callback }}"));
            }
            let params = params.join(",");
            let value = format!("std::sync::Arc::new(move |{params}| -> _ {{ {call} }})");
            let inputs = inputs.join(",");
            // A typed binding keeps the inferred output available for field
            // access, even when the caller gave no annotation. A cast to the
            // same trait object leaves the result unresolved until too late.
            Ok(format!("{{ let callback: std::sync::Arc<dyn Fn({inputs}) -> _ + Send + Sync> = {value}; callback }}"))
        }
    }

    #[cfg(rv_scanner)]
    pub(super) fn stored_argument(&self, scope: &Scope) -> bool {
        let Some(name) = self.words.as_slice().first() else { return false };
        let target = format!("rv_{name}");
        syntax::rv_stored_input(
            syntax::shared_tokens(self.words.all.clone()), self.words.pos as u64, callable_source(scope, name),
            self.declarations.is_function(&target), || self.declarations.typing.may_return_function(&target),
        )
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn stored_argument(&self, scope: &Scope) -> bool {
        let Some(name) = self.words.as_slice().first() else { return false };
        let binding = scope.bindings.get(name);
        let local = matches!(binding, Some(Binding::v_Immutable | Binding::v_Mutable | Binding::v_Lent(_)));
        let target = format!("rv_{name}");
        let declared = self.declarations.is_function(&target);
        let factory = binding.is_some() || name == "option_unwrap_or"
            || (declared && self.declarations.typing.may_return_function(&target));
        super::syntax::callback_value(self.words.all.clone(), self.words.pos, local, declared, factory)
    }

    pub(super) fn forward_value(&mut self, scope: &Scope, arity: usize) -> Result<String> {
        let value = self.expression(scope, 0)?;
        #[cfg(rv_scanner)]
        {
            Ok(syntax::rv_closure_forward(value, arity as u64, self.synchronous))
        }
        #[cfg(not(rv_scanner))]
        {
            let names = arguments(arity);
            let args = names.join(",");
            let call = if self.synchronous { format!("__stored({args})") }
                else { format!("__stored.rv_call({})", super::tuple_code(names)) };
            Ok(format!("{{ let __stored = {value}; move |{args}| {call} }}"))
        }
    }

    pub(super) fn invoke_value(&mut self, first: usize, value: &str, scope: &Scope) -> Result<String> {
        let ty = self.expression_type(scope, first);
        let signature = self.declarations.typing.callable(first, ty);
        let target = format!("({value})");
        let arguments = self.arguments_for(&target, scope, first, signature)?;
        self.declarations.typing.graph.call(first, ty, arguments.values.len());
        if self.synchronous { return Ok(arguments.render(&target)); }
        Ok(arguments.invoke(target))
    }
}

#[cfg(not(rv_scanner))]
#[derive(Default)]
struct Captures {
    setup: String,
    each: String,
    states: String,
    args: String,
}

#[cfg(not(rv_scanner))]
impl Captures {
    fn loan(&mut self, name: &str, writable: bool, value: String) {
        let kind = if writable { "mut" } else { "" };
        write!(self.args, "p_{name},").unwrap();
        write!(self.states, "p_{name}[{kind}]={value},").unwrap();
    }
}

// All blocks in one closure contribute their first use and any writes.
// Recording resolved names avoids treating field labels as captures.
#[cfg(rv_scanner)]
type Accesses = syntax::RvMap<String, (u64, bool)>;
#[cfg(rv_scanner)]
pub(super) type Uses = std::rc::Rc<std::cell::RefCell<Option<Accesses>>>;
#[cfg(not(rv_scanner))]
pub(super) type Uses = std::rc::Rc<std::cell::RefCell<BTreeMap<String, (usize, bool)>>>;

impl Scope {
    #[cfg(rv_scanner)]
    pub(super) fn begin_capture(&mut self, mode: ClosureMode, writable: bool) -> Uses {
        let uses = Uses::default();
        self.uses = Some(uses.clone());
        let action = matches!(mode, ClosureMode::Action { .. });
        self.action |= action;
        self.bindings.capture(action, writable);
        uses
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn begin_capture(&mut self, mode: ClosureMode, writable: bool) -> Uses {
        let uses = Uses::default();
        self.uses = Some(uses.clone());
        if matches!(mode, ClosureMode::Action { .. }) {
            self.action = true;
            for binding in self.bindings.values_mut() {
                *binding = match *binding {
                    Binding::v_Mutable => Binding::v_Lent(true),
                    Binding::v_Immutable => Binding::v_Lent(false),
                    other => other,
                };
            }
        } else if !writable {
            for binding in self.bindings.values_mut() {
                *binding = match *binding {
                    Binding::v_Mutable | Binding::v_Lent(_) => Binding::v_Immutable,
                    Binding::v_Callback(_, true) => Binding::v_FrozenCallback,
                    other => other,
                };
            }
        }
        uses
    }

    pub(super) fn record(&self, name: &str, pos: usize) {
        self.access(name, pos, false);
    }

    #[cfg(rv_scanner)]
    pub(super) fn access(&self, name: &str, pos: usize, write: bool) {
        if let Some(uses) = &self.uses {
            let mut state = uses.borrow_mut();
            let map = state.take().unwrap_or_else(Accesses::new);
            *state = Some(syntax::rv_record_access(map, name.to_owned(), pos as u64, write));
        }
    }

    #[cfg(not(rv_scanner))]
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
        let lent = self.action && matches!(self.bindings.get(name), Some(Binding::v_Lent(_)));
        let mut value = String::with_capacity(name.len() + extra + if lent { 5 } else { 2 });
        value.push_str(if lent { "(*p_" } else { "p_" });
        value.push_str(name);
        if lent { value.push(')'); }
        value
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn reborrow(&self, name: &str) -> String {
        if self.action || self.callback_refs { format!("&mut *p_{name}") } else { format!("&mut p_{name}") }
    }
}

impl Parser {
    pub(super) fn finish_closure(
        &mut self, scope: &Scope, uses: Uses, mode: ClosureMode, args: String,
        result: Option<String>, body: String, forward: bool,
    ) -> Result<String> {
        let captures = self.captures(scope, uses, mode, true)?;
        if forward {
            #[cfg(rv_scanner)]
            return Ok(syntax::rv_wait_closure(captures, args, body));
            #[cfg(not(rv_scanner))]
            return Ok(format!("{{ {}move |{args}| {body} }}", captures.setup));
        }
        #[cfg(rv_scanner)]
        {
            Ok(syntax::rv_closure_render(
                closure_style(mode), captures, args, result, body, self.synchronous,
            ))
        }
        #[cfg(not(rv_scanner))]
        {
            if matches!(mode, ClosureMode::Stored) {
                return Ok(self.owned_function(&args, &body, result.as_deref(), captures));
            }
            let annotation = result.as_ref().map_or_else(String::new, |ty| format!(" -> {ty}"));
            if let ClosureMode::Action { .. } = mode {
                return Ok(self.action_closure(captures, &args, &annotation, &body));
            }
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
    }

    #[cfg(rv_scanner)]
    pub(super) fn action_argument(
        &mut self, scope: &Scope, arity: usize, stored: bool,
    ) -> Result<String> {
        use syntax::rv_ActionInput::*;
        let name = self.words.as_slice().first().map(String::as_str).unwrap_or("");
        match syntax::rv_action_input(name.to_owned(), callable_source(scope, name), stored) {
            v_Closure => self.closure(scope, ClosureMode::Action { arity }),
            v_Stored => self.expression(scope, 0),
            v_Borrow => self.callback_argument(scope, arity, true, true, true),
            v_Adapt => {
                let callback = self.callback_argument(scope, arity, true, true, true)?;
                Ok(syntax::rv_closure_action(callback, arity as u64))
            }
        }
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn action_argument(
        &mut self, scope: &Scope, arity: usize, stored: bool,
    ) -> Result<String> {
        if self.at("|") || self.at("||") {
            return self.closure(scope, ClosureMode::Action { arity });
        }
        let reborrow = matches!(self.words.as_slice().first().and_then(|name| scope.bindings.get(name)),
            Some(Binding::v_Callback(_, true)));
        if stored { return self.expression(scope, 0); }
        let callback = self.callback_argument(scope, arity, true, true, true)?;
        if reborrow { return Ok(callback); }
        let args = arguments(arity);
        let values = args.join(",");
        let pattern = super::tuple_code(args);
        Ok(format!("{{ let action = {callback}; RvDirect(async move |{pattern}| action({values}).await) }}"))
    }

    #[cfg(not(rv_scanner))]
    fn action_closure(
        &mut self, captures: Captures, pattern: &str, annotation: &str, body: &str,
    ) -> String {
        let Captures { setup, states, args, .. } = captures;
        let call = format!("async move |{args}{pattern}|{annotation} {body}");
        if states.is_empty() {
            format!("{{ {setup}RvDirect({call}) }}")
        } else {
            format!("{{ {setup}rv_borrow!({states}=>{call}) }}")
        }
    }
}
