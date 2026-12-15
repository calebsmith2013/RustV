// SPDX-License-Identifier: GPL-3.0-only
//! Parse methods using the same generics, argument ordering and task scopes
//! as free functions. The receiver is a RustV value, evaluated exactly once.
use super::{Arguments, Parser, Result, Scope};

impl Parser {
    pub(super) fn implementation(&mut self) -> Result<String> {
        self.expect("impl")?;
        let generics = self.type_parameters(None)?;
        let Some(owner) = self.words.as_slice().first().cloned() else {
            return Err("unexpected end of file".into());
        };
        if let Err(error) = self.declarations.methods.implementation(&owner, &self.declarations.namespace) {
            self.take()?;
            return Err(error);
        }
        let target = self.ty()?;
        self.expect("{")?;
        let mut code = format!("impl{} {target} {{\n", generics.declaration());
        while !self.at("}") {
            self.declarations.begin_item();
            self.declarations.bind_parameters(None, &generics.names);
            let start = self.words.pos;
            if self.at("pub") { self.take()?; }
            let method = self.function(None, self.standard.contains("native"), Some(&owner))?;
            if let Some(trace) = &mut self.trace { trace.record(start..self.words.pos, &method); }
            code.push_str(&method);
        }
        self.expect("}")?;
        code.push_str("}\n");
        Ok(code)
    }

    pub(super) fn method_call(
        &mut self, scope: &Scope, first: usize, receiver: String, name: &str,
    ) -> Result<String> {
        let before = self.words.pos - 2;
        let methods = &self.declarations.methods;
        if !methods.named(name) && self.at("(") && self.declarations.has_field(name) {
            return self.invoke_value(&format!("({receiver}).p_{name}"), scope);
        }
        let owner = methods.receiver(&self.words.all[first..before], &scope.receivers);
        let target = match methods.resolve(owner.as_deref(), name, &self.declarations.namespace) {
            Ok(key) => key,
            Err(_) if !self.external.is_empty() && owner.is_none() => {
                return self.call(&format!("({receiver}).{name}"), scope);
            }
            Err(message) => return Err(message),
        };
        let types = if self.at(":") {
            self.path_separator()?;
            self.expect("<")?;
            format!("::<{}>", self.call_types()?.join(","))
        } else {
            String::new()
        };
        let Arguments { setup, values, omitted } = self.call_arguments(&target, scope)?;
        let expected = self.declarations.parameter_names(&target).unwrap().len();
        if values.len() != expected {
            return Err(format!("method {name} expects {}, got {}",
                super::super::declarations::arguments(expected), values.len()));
        }
        let prefix = if omitted { "__defaults_" } else { "" };
        let value = if setup.is_empty() { &receiver } else { "__receiver" };
        let call = format!("({value}).{prefix}rv_{name}{types}({})", values.join(","));
        let call = if self.synchronous { call } else { format!("Box::pin({call}).await") };
        Ok(if setup.is_empty() {
            call
        } else {
            format!("{{ let __receiver = {receiver}; {setup}{call} }}")
        })
    }
}
