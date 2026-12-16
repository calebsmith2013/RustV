// SPDX-License-Identifier: GPL-3.0-only
//! Parse methods using the same generics, argument ordering and task scopes
//! as free functions. The receiver is a RustV value, evaluated exactly once.
use super::super::methods::Lookup;
use super::{Arguments, Parser, Result, Scope};

#[derive(Clone, Copy)]
pub(super) enum FunctionKind<'a> {
    Free,
    Host,
    Method(&'a str),
    Required(&'a str),
    Implementation(&'a str),
}

impl<'a> FunctionKind<'a> {
    pub(super) fn owner(self) -> Option<&'a str> {
        match self {
            Self::Free | Self::Host => None,
            Self::Method(name) | Self::Required(name) | Self::Implementation(name) => Some(name),
        }
    }
}

impl Parser {
    #[cfg(rv_scanner)]
    fn type_bounds(&mut self, name: &str) -> Result<String> {
        let (next, bound) = super::super::scanner::trait_bounds(
            self.words.all.clone(), self.words.pos, name, self.freestanding,
            self.declarations.contracts.members.keys().cloned().collect(),
        );
        self.words.pos = next;
        bound
    }

    // Parse arguments with the normal type reader so aliases, type parameters
    // and qualified library types get the same checks as function inputs.
    fn trait_arguments(&mut self, name: &str, bindings: bool) -> Result<String> {
        let arity = self.declarations.contracts.arity.get(name).copied().unwrap_or(0);
        let mut args = Vec::new();
        let mut labels = std::collections::BTreeSet::new();
        let start = self.words.pos;
        let explicit = self.at("<");
        if explicit {
            self.discard()?;
            while !self.at(">") {
                if self.words.as_slice().get(1).is_some_and(|w| w == "=") {
                    let key = self.name()?;
                    if !bindings {
                        return Err("define associated types inside the implementation".into());
                    }
                    if !self.declarations.typing.has_member(name, &key) {
                        return Err(format!("associated type {key} is not part of trait {name}"));
                    }
                    if !labels.insert(key.clone()) {
                        return Err(format!("duplicate associated type {key} for {name}"));
                    }
                    self.expect("=")?;
                    let first = self.words.pos;
                    let ty = self.ty()?;
                    let id = self.declarations.annotation(&self.words.all[first..self.words.pos]);
                    self.declarations.typing.member_bounds(first, name, &key, id);
                    args.push(format!("rv_{key}={ty}"));
                } else {
                    if !labels.is_empty() {
                        return Err("put positional trait arguments before associated type bindings".into());
                    }
                    args.push(self.ty()?);
                }
                if !self.at(",") { break; }
                self.discard()?;
            }
            self.expect(">")?;
        }
        let count = args.len() - labels.len();
        if count != arity || explicit && args.is_empty() {
            return Err(format!("trait {name} expects {arity} type arguments, got {count}"));
        }
        if args.is_empty() { return Ok(String::new()); }
        if count != 0 {
            self.declarations.trait_use(name, start - 1, &self.words.all[start..self.words.pos], count);
        }
        Ok(format!("<{}>", args.join(",")))
    }

    pub(super) fn applied_bounds(
        &mut self, start: usize, rendered: &mut [String],
    ) -> Result<()> {
        let end = self.words.pos;
        let words = self.words.all.clone();
        for (slot, index, name) in super::super::generics::bounds(&words[start..end]) {
            let pos = start + index + 1;
            if words.get(pos).is_none_or(|t| t != "<")
                && !self.declarations.contracts.arity.contains_key(name)
            { continue; }
            self.words.pos = pos;
            let code = self.trait_arguments(name, true)?;
            if !code.is_empty() {
                let Some(bound) = rendered.get_mut(slot) else { return Err("invalid trait parameter".into()); };
                let target = format!("rv_{name}");
                *bound = bound.split(" + ").map(|b| {
                    if b == target { format!("{target}{code}") } else { b.to_owned() }
                }).collect::<Vec<_>>().join(" + ");
            }
        }
        self.words.pos = end;
        Ok(())
    }

    pub(super) fn trait_definition(&mut self) -> Result<String> {
        self.expect("trait")?;
        let name = self.name()?;
        self.declarations.contracts.define(&name)?;
        let generics = self.type_header(Some(&name))?;
        self.exports.push(format!("rv_{name}"));
        let bounds = if self.at(":") {
            self.discard()?;
            let start = self.words.pos - 1;
            let mut bounds = self.type_bounds(&name).map_err(|mut message| {
                if message.starts_with("unknown bound ") {
                    self.declarations.contracts.bound_hint(
                        &mut message, &self.words.all, self.words.pos.saturating_sub(1),
                        self.freestanding, self.standard.contains("json"),
                    );
                }
                message
            })?;
            self.applied_bounds(start, std::slice::from_mut(&mut bounds))?;
            if bounds.contains("::DeserializeOwned") && !self.standard.contains("json") {
                return Err("the json bound requires use std json;".into());
            }
            bounds
        } else { String::new() };
        self.expect("{")?;
        let mut members = std::collections::BTreeSet::new();
        let mut code = format!("#[allow(async_fn_in_trait)] pub trait rv_{name}{}: Clone + Sized{bounds} {{\n", generics.declaration());
        while !self.at("}") {
            self.declarations.begin_item();
            self.declarations.bind_parameters(None, &generics.names);
            self.declarations.contracts.bind(&generics.names, &generics.bounds);
            self.declarations.bind_parameters(None, &["rv_Self".into()]);
            if self.at("type") {
                self.discard()?;
                let member = self.name()?;
                if !members.insert(member.clone()) {
                    return Err(format!("duplicate associated type {member} in trait {name}"));
                }
                if Self::reserved_type(&member) {
                    return Err(format!("reserved associated type {member}"));
                }
                let mut bounds = String::new();
                if self.at(":") {
                    let first = self.words.pos;
                    self.discard()?;
                    bounds = self.type_bounds(&member)?;
                    self.applied_bounds(first, std::slice::from_mut(&mut bounds))?;
                    if bounds.contains("::DeserializeOwned") && !self.standard.contains("json") {
                        return Err("the json bound requires use std json;".into());
                    }
                }
                self.expect(";")?;
                code.push_str(&format!("type rv_{member}: Clone{bounds};\n"));
            } else {
                code.push_str(&self.function(None, false, FunctionKind::Required(&name))?);
            }
        }
        self.expect("}")?;
        code.push_str("}\n");
        Ok(code)
    }

    pub(super) fn implementation(&mut self) -> Result<String> {
        self.expect("impl")?;
        let header = self.words.pos;
        let generics = self.type_header(None)?;
        let params = header..self.words.pos;
        let after = super::super::generics::after(self.words.as_slice(), 1);
        let mut arguments = String::new();
        let contract = if self.words.as_slice().get(after).is_some_and(|t| t == "for") {
            let name = self.name()?;
            arguments = self.trait_arguments(&name, false)?;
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
            format!("rv_{name}{arguments} for ")
        } else { String::new() };
        let start = self.words.pos;
        let target = self.ty()?;
        if let Some(contract) = &contract {
            let id = self.declarations.annotation(&self.words.all[start..self.words.pos]);
            if let Some((bounds, site)) = self.declarations.contracts.parents.get(contract) {
                for bound in bounds {
                    self.declarations.typing.graph.bound(start, id, bound, Some(site));
                }
            }
        }
        self.expect("{")?;
        let mut code = format!("impl{} {base}{target} {{\n", generics.declaration());
        let mut members = Vec::new();
        let mut definitions = Vec::new();
        let mut provided = Vec::new();
        let mut locations = Vec::new();
        while !self.at("}") {
            self.declarations.begin_item();
            self.declarations.bind_parameters(None, &generics.names);
            self.declarations.bind_parameters(None, &["rv_Self".into()]);
            self.declarations.contracts.bind(&generics.names, &generics.bounds);
            if self.at("type") {
                self.discard()?;
                let Some(contract) = &contract else {
                    return Err("an associated type needs a trait implementation".into());
                };
                definitions.push(self.words.pos);
                let name = self.name()?;
                self.expect("=")?;
                let first = self.words.pos;
                self.declarations.typing.bind_type_header(&self.words.all[params.clone()]);
                let ty = self.ty()?;
                let id = self.declarations.annotation(&self.words.all[first..self.words.pos]);
                self.declarations.typing.member_bounds(first, contract, &name, id);
                self.expect(";")?;
                code.push_str(&format!("type rv_{name} = {ty};\n"));
                members.push(name);
                continue;
            }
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
                provided.push(super::super::constraints::Requirement { name, labels, defaulted: false });
            }
            if let Some(trace) = &mut self.trace { trace.record(start..self.words.pos, &method); }
            code.push_str(&method);
        }
        if let Some(contract) = &contract {
            if let Some((index, message)) = self.declarations.typing.check_types(contract, members) {
                self.words.pos = definitions.get(index).copied().unwrap_or(self.words.pos) + 1;
                return Err(message);
            }
            if let Some((index, message)) = self.declarations.contracts.check(contract, &provided) {
                self.words.pos = locations.get(index).copied().unwrap_or(self.words.pos) + 1;
                return Err(message);
            }
            for (method, location) in provided.iter().zip(locations) {
                if let Some(problem) = self.declarations.typing.signature_problem(
                    &owner, contract, &method.name, &method.labels,
                ) {
                    self.words.pos = location + 1;
                    return Err(problem);
                }
            }
        }
        self.expect("}")?;
        code.push_str("}\n");
        Ok(code)
    }

    // An associated call has no runtime receiver. Keep its type arguments
    // distinct from any explicit parameters on the function itself.
    pub(super) fn associated_call(
        &mut self, scope: &Scope, first: usize, owner: &str, path: String, ty: super::super::inference::Id,
    ) -> Result<String> {
        self.expect(".")?;
        let pos = self.words.pos;
        let name = self.name()?;
        let target = self.declarations.methods.resolve(Some(owner), &name,
            &self.declarations.namespace, Lookup::Associated, |_, _| false)?;
        let (types, slots) = self.method_arguments()?;
        if scope.stored_body { self.deferred_calls.insert(target.clone()); }
        let signature = self.declarations.typing.specialize(&target, Some(pos), &slots, ty);
        let Arguments { setup, values, omitted, .. } = self.arguments_for(&target, scope, first, signature)?;
        let expected = self.declarations.parameter_names(&target).unwrap().len();
        if values.len() != expected {
            return Err(format!("associated function {owner}.{name} expects {}, got {}",
                super::super::declarations::arguments(expected), values.len()));
        }
        let prefix = if omitted { "__defaults_" } else { "" };
        let call = format!("{path}::{prefix}rv_{name}{types}({})", values.join(","));
        let call = if self.synchronous { call } else { format!("Box::pin({call}).await") };
        Ok(if setup.is_empty() { call } else { format!("{{ {setup}{call} }}") })
    }

    fn method_arguments(&mut self) -> Result<(String, Vec<super::super::inference::Id>)> {
        if !self.at(":") { return Ok((String::new(), Vec::new())); }
        self.path_separator()?;
        self.expect("<")?;
        let (types, slots) = self.instantiation()?;
        Ok((format!("::<{}>", types.join(",")), slots))
    }

    // User iteration is a single ordinary method call. It must select a
    // visible receiver, including when it comes from a trait bound. Keep
    // the original expression inside the call so it executes exactly once.
    pub(super) fn iteration_source(
        &mut self, scope: &Scope, first: usize, expression: &mut String, ty: super::super::inference::Id,
    ) -> Result<super::super::inference::Id> {
        let methods = &self.declarations.methods;
        if !methods.named("iter") { return Ok(ty); }
        let source = self.declarations.typing.resolved(ty);
        let graph = &self.declarations.typing.graph;
        let parameter = graph.parameter_name(source);
        let owner = match (parameter, graph.parts(source)) {
            (Some(name), _) if name != "Self" => name.to_owned(),
            (None, Some((name, _))) if methods.declared(name) => name.to_owned(),
            (None, Some((name, _))) if name != "?" => return Ok(ty),
            _ => {
                let Some(owner) = methods.receiver(&self.words.all[first..self.words.pos], &scope.receivers)
                    else { return Ok(ty) };
                owner
            }
        };
        let resolved = self.declarations.contracts.receiver(&owner, "iter")?;
        if !methods.known(resolved) {
            if parameter.is_some() {
                return Err(format!("no bound on {owner} provides method iter"));
            }
            return Ok(ty);
        }
        let target = methods.resolve(Some(resolved), "iter", &self.declarations.namespace, Lookup::Method, |_, _| false)?;
        let output = self.declarations.typing.iterator_method(&target, first, source)?;
        if scope.stored_body { self.deferred_calls.insert(target); }
        *expression = if self.synchronous {
            format!("({expression}).rv_iter()")
        } else {
            format!("Box::pin(({expression}).rv_iter()).await")
        };
        Ok(output)
    }

    pub(super) fn method_call(
        &mut self, scope: &Scope, first: usize, receiver: String, name: &str, ty: super::super::inference::Id,
    ) -> Result<String> {
        let before = self.words.pos - 2;
        // A projection like make(value)?.item can still be linked to
        // the caller's type parameter. Resolve it before considering
        // concrete methods with the same name.
        let ty = self.declarations.typing.resolved(ty);
        let methods = &self.declarations.methods;
        if self.at("(") && (self.declarations.typing.has_standard_field(ty, name)
            || !methods.named(name) && self.declarations.has_field(name)) {
            let field = self.declarations.typing.field(self.words.pos - 1, ty, &format!("p_{name}"));
            self.declarations.typing.graph.remember(first, self.words.pos, field);
            return self.invoke_value(first, &format!("({receiver}).p_{name}"), scope);
        }
        // Pattern bindings and callback arguments can have a precise type
        // without a named local or a constructor in the expression.
        let parameter = self.declarations.typing.graph.parameter_name(ty).filter(|&n| n != "Self");
        let owner = parameter.map(str::to_owned).or_else(|| self.declarations.typing.graph.parts(ty)
            .filter(|(name, _)| methods.declared(name))
            .map(|(name, _)| name.to_owned()))
            .or_else(|| methods.receiver(&self.words.all[first..before], &scope.receivers));
        let resolved = owner.as_deref().map(|ty| self.declarations.contracts.receiver(ty, name)).transpose()?;
        if let Some(parameter) = parameter {
            if resolved == Some(parameter) {
                return Err(format!("no bound on {parameter} provides method {name}"));
            }
        }
        let pending = ty != 0 && !resolved.is_some_and(|name| methods.known(name));
        let lookup = if pending { Lookup::Layout } else { Lookup::Method };
        let target = match methods.resolve(resolved, name, &self.declarations.namespace, lookup,
            |a, b| self.declarations.same_parameters(a, b)) {
            Ok(key) => key,
            Err(_) if !self.external.is_empty() && owner.is_none() => {
                return self.call(&format!("({receiver}).{name}"), scope);
            }
            Err(message) => return Err(message),
        };
        let (types, slots) = self.method_arguments()?;
        if scope.stored_body { self.deferred_calls.insert(target.clone()); }
        let signature = if pending {
            self.declarations.typing.deferred_method(before + 1, ty, slots)
        } else {
            self.declarations.typing.specialize(&target, Some(before + 1), &slots, ty)
        };
        let Arguments { setup, values, omitted, .. } = self.arguments_for(&target, scope, first, signature)?;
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
