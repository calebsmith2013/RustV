// SPDX-License-Identifier: GPL-3.0-only
//! Parse methods using the same generics, argument ordering and task scopes
//! as free functions. The receiver is a RustV value, evaluated exactly once.
#[cfg(not(rv_scanner))]
use super::super::methods::Lookup;
use super::{ArgumentContext, Arguments, Parser, Result, Scope, Value};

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
    #[cfg(rv_scanner)]
    fn trait_arguments(&mut self, name: &str, bindings: bool) -> Result<String> {
        use super::syntax::{rv_trait_arguments, rv_TraitRead as Read};
        let arity = self.declarations.contracts.arity.get(name).copied().unwrap_or(0);
        let start = self.words.pos;
        let words = self.words.all.clone();
        let (code, count) = rv_trait_arguments(
            name.to_owned(), arity as u64, bindings, start as u64,
            |at| words.get(at as usize).cloned().unwrap_or_default(),
            |step| {
                let mut member = false;
                let value = match step {
                    Read::v_Expect(word) => { self.expect(&word)?; String::new() }
                    Read::v_Type => self.ty()?,
                    Read::v_Name => {
                        let key = self.name()?;
                        member = self.declarations.typing.has_member(name, &key);
                        key
                    }
                    Read::v_Associated(key) => {
                        self.expect("=")?;
                        let first = self.words.pos;
                        let ty = self.ty()?;
                        let id = self.declarations.annotation(&words[first..self.words.pos]);
                        self.declarations.typing.member_bounds(first, name, &key, id);
                        ty
                    }
                };
                Ok((self.words.pos as u64, value, member))
            },
        )?;
        if count != 0 {
            self.declarations.trait_use(name, start - 1, &words[start..self.words.pos], count as usize);
        }
        Ok(code)
    }

    #[cfg(not(rv_scanner))]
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
        super::super::declarations::check_arity(name, arity, count)
            .map_err(|issue| format!("trait {issue}"))?;
        if explicit && args.is_empty() {
            return Err(format!("trait {name} takes no type arguments. Remove <>"));
        }
        if args.is_empty() { return Ok(String::new()); }
        if count != 0 {
            self.declarations.trait_use(name, start - 1, &self.words.all[start..self.words.pos], count);
        }
        Ok(format!("<{}>", args.join(",")))
    }

    #[cfg(rv_scanner)]
    pub(super) fn applied_bounds(
        &mut self, start: usize, rendered: &mut [String],
    ) -> Result<()> {
        let end = self.words.pos;
        let words = self.words.all.clone();
        let header = super::super::generics::read_header(&words[start..end]);
        let result = super::syntax::rv_applied_trait_bounds(
            super::syntax::RvList::new(rendered.to_vec()), header.p_bounds,
            |i| words.get(start + i as usize).cloned().unwrap_or_default(),
            |at, name, explicit| {
                if !explicit && !self.declarations.contracts.arity.contains_key(&name) {
                    return Ok(String::new());
                }
                self.words.pos = start + at as usize;
                self.trait_arguments(&name, true)
            },
        )?;
        rendered.clone_from_slice(result.as_slice());
        self.words.pos = end;
        Ok(())
    }

    #[cfg(not(rv_scanner))]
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

    // Keep member reads on the parser's cursor. The RustV driver decides
    // when to start a scope and which user declarations to check.
    #[cfg(rv_scanner)]
    fn read_member(
        &mut self, generics: &super::TypeParameters, params: std::ops::Range<usize>,
        kind: FunctionKind<'_>, step: super::syntax::rv_MemberRead,
    ) -> Result<(u64, String, super::syntax::RvList<String>)> {
        use super::syntax::{rv_MemberRead as Read, RvList};
        let mut labels = Vec::new();
        let value = match step {
            Read::v_Begin => {
                self.declarations.begin_item();
                let (names, lengths) = super::syntax::rv_parameter_names(
                    RvList::new(generics.names.clone()), RvList::new(generics.bounds.clone()), true,
                );
                self.declarations.install_parameters(None, names.into_vec());
                self.declarations.lengths.extend(lengths.into_vec());
                self.declarations.contracts.bind(&generics.names, &generics.bounds);
                String::new()
            }
            Read::v_Expect(word) => { self.expect(&word)?; String::new() }
            Read::v_Name => self.name()?,
            Read::v_Bounds(member) => {
                let first = self.words.pos;
                self.discard()?;
                let mut bounds = self.type_bounds(&member)?;
                self.applied_bounds(first, std::slice::from_mut(&mut bounds))?;
                self.check_bound_imports(&bounds)?;
                bounds
            }
            Read::v_Assigned(contract, name) => {
                self.expect("=")?;
                let first = self.words.pos;
                self.declarations.typing.bind_type_header(&self.words.all[params]);
                let ty = self.ty()?;
                let id = self.declarations.annotation(&self.words.all[first..self.words.pos]);
                self.declarations.typing.member_bounds(first, &contract, &name, id);
                ty
            }
            Read::v_Required => self.function(None, false, kind)?,
            Read::v_Method(public) => {
                let start = self.words.pos;
                if public { self.take()?; }
                let method = self.function(None, self.standard.contains("native"), kind)?;
                if let FunctionKind::Implementation(owner) = kind {
                    let key = super::super::methods::key(owner, &self.words.all[start + 1]);
                    labels = self.declarations.parameter_names(&key).unwrap_or_default().to_vec();
                }
                if let Some(trace) = &mut self.trace { trace.record(start..self.words.pos, &method); }
                method
            }
        };
        Ok((self.words.pos as u64, value, RvList::new(labels)))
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
                        self.freestanding, self.standard.contains("json"), self.standard.contains("csv"),
                    );
                }
                message
            })?;
            self.applied_bounds(start, std::slice::from_mut(&mut bounds))?;
            self.check_bound_imports(&bounds)?;
            bounds
        } else { String::new() };
        self.expect("{")?;
        #[cfg(rv_scanner)]
        {
            use super::syntax::{rv_member_body, rv_MemberOwner};
            let words = self.words.all.clone();
            let body = rv_member_body(
                rv_MemberOwner::v_Trait(name.clone(), bounds), generics.declaration(), String::new(),
                self.words.pos as u64, |at| words.get(at as usize).cloned().unwrap_or_default(),
                |step| self.read_member(&generics, 0..0, FunctionKind::Required(&name), step),
            )?;
            self.expect("}")?;
            Ok(body.p_code)
        }
        #[cfg(not(rv_scanner))]
        {
            let mut members = std::collections::BTreeSet::new();
            let mut code = format!("#[allow(async_fn_in_trait)] pub trait rv_{name}{}: Clone + Sized{bounds} {{\n", generics.declaration());
            while !self.at("}") {
                self.declarations.begin_item();
                self.declarations.bind_parameters(None, &generics.names);
                self.declarations.lengths.extend(generics.lengths());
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
                        self.check_bound_imports(&bounds)?;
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
        if let Some(name) = &contract {
            self.declarations.contracts.implement(name, &owner)?;
        }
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
        #[cfg(rv_scanner)]
        {
            use super::syntax::{rv_implementation_issue, rv_member_body, rv_MemberOwner, rv_Requirement, RvList};
            let words = self.words.all.clone();
            let (source, kind) = match &contract {
                Some(name) => (
                    rv_MemberOwner::v_Contract(name.clone(), arguments),
                    FunctionKind::Implementation(&owner),
                ),
                None => (rv_MemberOwner::v_Inherent, FunctionKind::Method(&owner)),
            };
            let body = rv_member_body(
                source, generics.declaration(), target, self.words.pos as u64,
                |at| words.get(at as usize).cloned().unwrap_or_default(),
                |step| self.read_member(&generics, params.clone(), kind, step),
            )?;
            let code = body.p_code.clone();
            if let Some(name) = &contract {
                let required = self.declarations.contracts.members[name].iter().map(|m| rv_Requirement {
                    p_name: m.name.clone(),
                    p_labels: RvList::new(m.labels.clone()),
                    p_defaulted: m.defaulted,
                }).collect();
                if let Some((at, message)) = rv_implementation_issue(
                    name.clone(), body, self.words.pos as u64,
                    RvList::new(self.declarations.typing.associated_names(name)), RvList::new(required),
                    |method, labels| self.declarations.typing.signature_problem(
                        &owner, name, &method, labels.as_slice(),
                    ),
                ) {
                    self.words.pos = at as usize;
                    return Err(message);
                }
            }
            self.expect("}")?;
            Ok(code)
        }
        #[cfg(not(rv_scanner))]
        {
            let base = contract.as_ref().map(|name| format!("rv_{name}{arguments} for ")).unwrap_or_default();
            let mut code = format!("impl{} {base}{target} {{\n", generics.declaration());
            let mut members = Vec::new();
            let mut definitions = Vec::new();
            let mut provided = Vec::new();
            let mut locations = Vec::new();
            while !self.at("}") {
                self.declarations.begin_item();
                self.declarations.bind_parameters(None, &generics.names);
                self.declarations.lengths.extend(generics.lengths());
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
    }

    // An associated call has no runtime receiver. Keep its type arguments
    // distinct from any explicit parameters on the function itself.
    pub(super) fn associated_call(
        &mut self, scope: &Scope, first: usize, owner: &str, path: String, ty: super::super::inference::Id,
    ) -> Result<String> {
        self.expect(".")?;
        let pos = self.words.pos;
        let name = self.name()?;
        #[cfg(rv_scanner)]
        let selected = super::super::scanner::rv_method_lookup(
            self.declarations.methods.clone(), Some(owner.into()), name.clone(),
            self.declarations.namespace.clone(), true, false, |_, _| false,
        );
        #[cfg(not(rv_scanner))]
        let selected = self.declarations.methods.resolve(Some(owner), &name,
            &self.declarations.namespace, Lookup::Associated, |_, _| false);
        let target = selected.inspect_err(|_| self.failure_code = Some("E0599"))?;
        let (types, slots) = self.method_arguments(&target)?;
        if scope.stored_body { self.deferred_calls.insert(target.clone()); }
        let signature = self.declarations.typing.method_signature(&target, pos, &slots, ty);
        self.checked_method(scope, Value { token: first, ty }, pos, &target, signature,
            Some(owner), path, types, false)
    }

    // Both associated functions and instance methods retain the declaration
    // slots until the argument order and any omitted defaults are known.
    fn checked_method(
        &mut self, scope: &Scope, receiver: Value, site: usize, target: &str,
        mut signature: super::super::semantic_types::Interface, owner: Option<&str>,
        expression: String, types: String, leaf: bool,
    ) -> Result<String> {
        let expected = self.declarations.parameter_names(target).unwrap().len();
        let method = super::super::ir::Method::new(site, receiver, &mut signature, expected, owner.is_some());
        let Arguments { setup, values, omitted, .. } = self.read_arguments(
            target, scope, receiver.token, signature, ArgumentContext::Method(&method))?;
        let Some(plan) = method.check(values.len(), omitted, !setup.is_empty(), self.synchronous) else {
            let name = &self.words.all[site];
            let what = match owner {
                Some(owner) => format!("associated function {owner}.{name}"),
                None => format!("method {name}"),
            };
            self.words.pos = site + 1;
            self.failure_code = Some("E0061");
            return Err(format!("{what} expects {}, got {}", super::super::declarations::arguments(expected), values.len()));
        };
        let location = self.runtime_site(site);
        if leaf && types.is_empty() {
            let mut args = values;
            // The hidden entry uses the defaults helper's ABI even when
            // every argument was explicit. Omission has already wrapped them.
            if !omitted {
                for &i in self.declarations.defaults(target) {
                    args[i] = format!("Some({})", args[i]);
                }
            }
            return Ok(plan.leaf(expression, &self.words.all[site], args, setup, location));
        }
        Ok(plan.render(expression, &self.words.all[site], types, values.join(","), setup, location))
    }

    fn method_arguments(&mut self, target: &str) -> Result<(String, Vec<super::super::inference::Id>)> {
        if !self.at(":") { return Ok((String::new(), Vec::new())); }
        self.path_separator()?;
        self.expect("<")?;
        let (types, slots) = self.call_instantiation(target)?;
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
        #[cfg(rv_scanner)]
        let Some(target) = super::super::scanner::rv_iteration_method(
            methods.clone(), self.declarations.namespace.clone(),
            parameter.map(str::to_owned), graph.parts(source).map(|(base, _)| base.to_owned()),
            || methods.receiver(&self.words.all[first..self.words.pos], &scope.receivers),
            |name| self.declarations.contracts.receiver(&name, "iter").map(str::to_owned),
        )? else { return Ok(ty) };
        #[cfg(not(rv_scanner))]
        let target = {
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
            methods.resolve(Some(resolved), "iter", &self.declarations.namespace, Lookup::Method, |_, _| false)?
        };
        let (output, plan) = self.declarations.typing.iterator_method(&target, first, source, self.synchronous)?;
        if scope.stored_body {
            if !self.synchronous { self.declarations.typing.stored_method(&target, first, source); }
            self.deferred_calls.insert(target);
        }
        *expression = plan.render(std::mem::take(expression), "iter", String::new(), String::new(),
            String::new(), self.runtime_site(first));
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
        #[cfg(rv_scanner)]
        let (target, pending, leaf) = {
            use super::super::scanner::{rv_method_dispatch, rv_MethodDispatch as Dispatch, rv_MethodSite};
            let graph = &self.declarations.typing.graph;
            let site = rv_MethodSite {
                p_name: name.into(), p_namespace: self.declarations.namespace.clone(),
                p_direct: self.at("("), p_typed: ty != 0,
                p_parameter: graph.parameter_name(ty).map(str::to_owned),
                p_base: graph.parts(ty).map(|(base, _)| base.to_owned()),
                p_external: !self.external.is_empty(), p_synchronous: self.synchronous,
                p_stored: scope.stored_body,
            };
            let dispatch = rv_method_dispatch(
                methods.clone(), site,
                || self.declarations.typing.has_standard_field(ty, name),
                || self.declarations.has_field(name),
                || methods.receiver(&self.words.all[first..before], &scope.receivers),
                |owner| self.declarations.contracts.receiver(&owner, name).map(str::to_owned),
                |a, b| self.declarations.same_parameters(&a, &b),
                |target| self.declarations.leaf_method(&target),
            ).inspect_err(|_| self.failure_code = Some("E0599"))?;
            match dispatch {
                Dispatch::v_Field => {
                    let field = self.declarations.typing.field(self.words.pos - 1, ty, &format!("p_{name}"));
                    self.declarations.typing.graph.remember(first, self.words.pos, field);
                    return self.invoke_value(first, &format!("({receiver}).p_{name}"), scope);
                }
                Dispatch::v_External => return self.call(&format!("({receiver}).{name}"), scope),
                Dispatch::v_Call(key, pending, leaf) => (key, pending, leaf),
            }
        };
        #[cfg(not(rv_scanner))]
        let (target, pending, leaf) = {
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
            let resolved = owner.as_deref().map(|ty| self.declarations.contracts.receiver(ty, name))
                .transpose().inspect_err(|_| self.failure_code = Some("E0599"))?;
            if let Some(parameter) = parameter {
                if resolved == Some(parameter) {
                    self.failure_code = Some("E0599");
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
                Err(message) => {
                    self.failure_code = Some("E0599");
                    return Err(message);
                }
            };
            // Layout-only resolution can borrow another type's signature.
            // Only a concrete, statically known receiver owns this hidden entry.
            let leaf = !self.synchronous && !scope.stored_body && !pending && parameter.is_none()
                && self.declarations.leaf_method(&target)
                && self.declarations.typing.graph.parts(ty).is_some_and(|(base, _)|
                    resolved == Some(base) && super::super::methods::key(base, name) == target);
            (target, pending, leaf)
        };
        let (types, slots) = self.method_arguments(&target)?;
        if scope.stored_body { self.deferred_calls.insert(target.clone()); }
        let stored = scope.stored_body && !self.synchronous;
        let signature = if pending {
            self.declarations.typing.deferred_method(before + 1, ty, slots, stored)
        } else {
            if stored { self.declarations.typing.stored_method(&target, before + 1, ty); }
            self.declarations.typing.method_signature(&target, before + 1, &slots, ty)
        };
        self.checked_method(scope, Value { token: first, ty }, before + 1, &target, signature,
            None, receiver, types, leaf)
    }
}
