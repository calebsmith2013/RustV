// SPDX-License-Identifier: GPL-3.0-only
//! A function value owns snapshots. Existing callback parameters may still
//! borrow a caller's locals, so they cannot escape into a stored closure.
use super::super::{inference::Id, semantic_types};
use super::{Binding, Parser, Result, Scope};
use std::collections::BTreeMap;
use std::fmt::Write;

fn arguments(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("arg{i}")).collect()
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

    pub(super) fn snapshot(&mut self, scope: &Scope, start: usize, borrowed: bool) -> Result<String> {
        let mut captured = BTreeMap::new();
        let words = &self.words.all;
        for i in start..self.words.pos {
            let name = &words[i];
            let Some(binding) = scope.bindings.get(name) else { continue };
            if i > start && words[i - 1] == "." || i >= 2 && words[i - 2] == ":" && words[i - 1] == ":" {
                continue;
            }
            if words.get(i + 1).is_some_and(|s| s == ":") && words.get(i + 2).is_some_and(|s| s != ":") {
                continue;
            }
            if borrowed && matches!(binding, Binding::Callback { writable: false, .. }) {
                let moved = self.move_callback(scope, i, name);
                if !moved {
                    self.shared_callbacks.insert(name.clone());
                }
                captured.insert(name, moved);
                continue;
            }
            if matches!(binding, Binding::Callback { .. } | Binding::FrozenCallback) {
                return Err(format!("stored function cannot capture borrowed callback {name}"));
            }
            captured.insert(name, false);
        }
        let mut setup = String::new();
        for (name, moved) in captured {
            if moved {
                write!(setup, "let p_{name} = p_{name}; ").unwrap();
            } else {
                write!(setup, "let p_{name} = Clone::clone(&p_{name}); ").unwrap();
            }
        }
        Ok(setup)
    }

    pub(super) fn owned_function(
        &self, params: &[String], body: &str, output: Option<&str>, captures: &str,
    ) -> String {
        let args = params.join(",");
        let result = output.unwrap_or("_");
        let (result, inner) = if self.synchronous {
            (result.to_owned(), body.to_owned())
        } else {
            // Clone snapshots into each future. Calling the same function
            // twice must not move a capture out of its environment.
            let future = format!("std::pin::Pin<Box<dyn std::future::Future<Output={result}> + Send>>");
            (future, format!("{{ {captures}Box::pin(async move {body}) }}"))
        };
        // Leave coercion to the expected type so a record argument's
        // fields can be resolved while checking the closure body.
        format!("{{ {captures}std::sync::Arc::new(move |{args}| -> {result} {inner}) }}")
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
        for (i, param) in params.iter_mut().enumerate() {
            let slot = self.declarations.callback_slot(&target, i).map(|slot| slot.arity)
                .or_else(|| callbacks.iter().find(|(index, _)| *index == i).map(|(_, n)| *n));
            if let Some(n) = slot {
                // A stored callback is an Arc. The original declaration
                // borrows a callable, so forward the owned value by closure.
                let values = (0..n).map(|j| format!("item{j}")).collect::<Vec<_>>().join(",");
                args[i] = format!("move |{values}| {param}({values})");
                let inputs = vec!["_"; n].join(",");
                let output = if self.synchronous { "_" }
                    else { "std::pin::Pin<Box<dyn std::future::Future<Output=_> + Send>>" };
                write!(param, ": std::sync::Arc<dyn Fn({inputs}) -> {output} + Send + Sync>").unwrap();
            }
        }
        let mut call = if Self::uses_site(&target) {
            self.site_value(first, &args)
        } else {
            format!("{target}{suffix}({})", args.join(","))
        };
        // Use the callee's future directly. A second async block forces
        // the backend to prove Send across borrowed callback lifetimes.
        let result = if self.synchronous { "_" } else {
            call = format!("Box::pin({call})");
            "std::pin::Pin<Box<dyn std::future::Future<Output=_> + Send>>"
        };
        let params = params.join(",");
        let value = format!("std::sync::Arc::new(move |{params}| -> {result} {{ {call} }})");
        let mut inputs = vec!["_"; arity];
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
                    };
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
        let local = matches!(binding, Some(Binding::Immutable | Binding::Mutable));
        let target = format!("rv_{name}");
        let declared = self.declarations.is_function(&target);
        let factory = binding.is_some() || name == "option_unwrap_or"
            || (declared && self.declarations.typing.may_return_function(&target));
        super::syntax::callback_value(self.words.all.clone(), self.words.pos, local, declared, factory)
    }

    pub(super) fn forward_value(&mut self, scope: &Scope, arity: usize) -> Result<String> {
        let value = self.expression(scope, 0)?;
        let args = arguments(arity).join(",");
        Ok(format!("{{ let __stored = {value}; move |{args}| __stored({args}) }}"))
    }

    pub(super) fn invoke_value(&mut self, first: usize, value: &str, scope: &Scope) -> Result<String> {
        let ty = self.expression_type(scope, first);
        let signature = self.declarations.typing.callable(first, ty);
        let target = format!("({value})");
        let arguments = self.arguments_for(&target, scope, first, signature)?;
        self.declarations.typing.graph.call(first, ty, arguments.values.len());
        let call = arguments.render(&target);
        Ok(if self.synchronous { call } else { format!("{call}.await") })
    }
}
