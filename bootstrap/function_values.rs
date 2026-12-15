// SPDX-License-Identifier: GPL-3.0-only
//! A function value owns snapshots. Existing callback parameters may still
//! borrow a caller's locals, so they cannot escape into a stored closure.
use super::{Binding, Parser, Result, Scope};
use std::collections::BTreeSet;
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

    pub(super) fn snapshot(&self, scope: &Scope, start: usize) -> Result<String> {
        let mut captured = BTreeSet::new();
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
            if matches!(binding, Binding::Callback { .. } | Binding::FrozenCallback) {
                return Err(format!("stored function cannot capture borrowed callback {name}"));
            }
            captured.insert(name);
        }
        let mut setup = String::new();
        for name in captured {
            write!(setup, "let p_{name} = Clone::clone(&p_{name}); ").unwrap();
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

    pub(super) fn function_reference(&self, target: &str, arity: usize) -> String {
        let params = arguments(arity);
        let wait = if self.synchronous { "" } else { ".await" };
        let body = format!("{{ {target}({}){wait} }}", params.join(","));
        let value = self.owned_function(&params, &body, None, "");
        let inputs = vec!["_"; arity].join(",");
        format!("({value} as std::sync::Arc<dyn Fn({inputs}) -> _ + Send + Sync>)")
    }

    pub(super) fn stored_argument(&self, scope: &Scope) -> bool {
        let words = self.words.as_slice();
        let Some(name) = words.first() else { return false };
        // Bare callback names have always referred to declared functions
        // even if a pattern or local happens to bind a same-named value.
        // Parentheses explicitly select the local, as in apply(x, (f)).
        if matches!(words.get(1).map(String::as_str), Some("," | ")"))
            && self.declarations.is_function(&format!("rv_{name}"))
        {
            return false;
        }
        if matches!(scope.bindings.get(name), Some(Binding::Immutable | Binding::Mutable))
            || matches!(name.as_str(), "if" | "match" | "(")
        {
            return true;
        }
        if matches!(name.as_str(), "|" | "||") {
            return false;
        }
        match words.get(1).map(String::as_str) {
            Some("[") => true,
            Some(".") => words.get(3).is_some_and(|s| s == "("),
            Some("(") => {
                // A bare call in a callback slot needs a factory. Use the
                // declaration index, which also includes later files. Keep
                // the by-name hint for an accidental draw() or a typo.
                if scope.bindings.contains_key(name)
                    || name == "option_unwrap_or"
                    || self.declarations.typing.may_return_function(&format!("rv_{name}"))
                {
                    return true;
                }
                // A call returning a container can still yield a function
                // through indexing, a field or the propagation operator.
                let mut depth = 0;
                for (index, token) in words.iter().enumerate().skip(1) {
                    match token.as_str() {
                        "(" => depth += 1,
                        ")" => depth -= 1,
                        _ => continue,
                    }
                    if depth == 0 {
                        return words.get(index + 1)
                            .is_some_and(|s| matches!(s.as_str(), "[" | "." | "?" | "("));
                    }
                }
                false
            }
            _ => false,
        }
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
