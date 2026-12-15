// SPDX-License-Identifier: GPL-3.0-only
//! Parse methods using the same generics, argument ordering and task scopes
//! as free functions. The receiver is a RustV value, evaluated exactly once.
use super::{Arguments, Parser, Result, Scope};

#[derive(Clone, Copy)]
pub(super) enum FunctionKind<'a> {
    Free,
    Method(&'a str),
    Required(&'a str),
    Implementation(&'a str),
}

impl<'a> FunctionKind<'a> {
    pub(super) fn owner(self) -> Option<&'a str> {
        match self {
            Self::Free => None,
            Self::Method(name) | Self::Required(name) | Self::Implementation(name) => Some(name),
        }
    }
}

impl Parser {
    pub(super) fn trait_definition(&mut self) -> Result<String> {
        self.expect("trait")?;
        let name = self.name()?;
        self.declarations.contracts.define(&name)?;
        self.exports.push(format!("rv_{name}"));
        self.expect("{")?;
        let mut code = format!("#[allow(async_fn_in_trait)] pub trait rv_{name}: Clone + Sized {{\n");
        while !self.at("}") {
            self.declarations.begin_item();
            self.declarations.bind_parameters(None, &["rv_Self".into()]);
            code.push_str(&self.function(None, false, FunctionKind::Required(&name))?);
        }
        self.expect("}")?;
        code.push_str("}\n");
        Ok(code)
    }

    pub(super) fn implementation(&mut self) -> Result<String> {
        self.expect("impl")?;
        let generics = self.type_parameters(None)?;
        let contract = if self.words.as_slice().get(1).is_some_and(|t| t == "for") {
            let name = self.name()?;
            self.expect("for")?;
            Some(name)
        } else { None };
        let Some(owner) = self.words.as_slice().first().cloned() else {
            return Err("unexpected end of file".into());
        };
        if let Err(error) = self.declarations.methods.implementation(&owner, &self.declarations.namespace) {
            self.discard()?;
            return Err(error);
        }
        let base = if let Some(name) = &contract {
            self.declarations.contracts.implement(name, &owner)?;
            format!("rv_{name} for ")
        } else { String::new() };
        let target = self.ty()?;
        self.expect("{")?;
        let mut code = format!("impl{} {base}{target} {{\n", generics.declaration());
        let mut provided = Vec::new();
        let mut locations = Vec::new();
        while !self.at("}") {
            self.declarations.begin_item();
            self.declarations.bind_parameters(None, &generics.names);
            self.declarations.bind_parameters(None, &["rv_Self".into()]);
            self.declarations.contracts.bind(&generics.names, &generics.bounds);
            let start = self.words.pos;
            let kind = if contract.is_some() {
                FunctionKind::Implementation(&owner)
            } else {
                if self.at("pub") { self.take()?; }
                FunctionKind::Method(&owner)
            };
            let method = self.function(None, self.standard.contains("native"), kind)?;
            if contract.is_some() {
                let name = self.words.all[start + 1].clone();
                let key = super::super::methods::key(&owner, &name);
                let labels = self.declarations.parameter_names(&key).unwrap_or_default().to_vec();
                locations.push(start + 1);
                provided.push(super::super::constraints::Requirement { name, labels });
            }
            if let Some(trace) = &mut self.trace { trace.record(start..self.words.pos, &method); }
            code.push_str(&method);
        }
        if let Some(contract) = &contract {
            if let Some((index, message)) = self.declarations.contracts.check(contract, &provided) {
                self.words.pos = locations.get(index).copied().unwrap_or(self.words.pos) + 1;
                return Err(message);
            }
        }
        self.expect("}")?;
        code.push_str("}\n");
        Ok(code)
    }

    pub(super) fn method_call(
        &mut self, scope: &Scope, first: usize, receiver: String, name: &str, ty: super::super::inference::Id,
    ) -> Result<String> {
        let before = self.words.pos - 2;
        let methods = &self.declarations.methods;
        if !methods.named(name) && self.at("(") && self.declarations.has_field(name) {
            let field = self.declarations.typing.field(self.words.pos - 1, ty, &format!("p_{name}"));
            self.declarations.typing.graph.remember(first, self.words.pos, field);
            return self.invoke_value(first, &format!("({receiver}).p_{name}"), scope);
        }
        let owner = methods.receiver(&self.words.all[first..before], &scope.receivers);
        let resolved = owner.as_deref().map(|ty| self.declarations.contracts.receiver(ty, name)).transpose()?;
        let target = match methods.resolve(resolved, name, &self.declarations.namespace, |a, b| self.declarations.same_parameters(a, b)) {
            Ok(key) => key,
            Err(_) if !self.external.is_empty() && owner.is_none() => {
                return self.call(&format!("({receiver}).{name}"), scope);
            }
            Err(message) => return Err(message),
        };
        let (types, slots) = if self.at(":") {
            self.path_separator()?;
            self.expect("<")?;
            let (types, slots) = self.instantiation()?;
            (format!("::<{}>", types.join(",")), slots)
        } else {
            (String::new(), Vec::new())
        };
        if scope.stored_body { self.deferred_calls.insert(target.clone()); }
        let Arguments { setup, values, omitted } = self.call_arguments(&target, scope, first, &slots)?;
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
