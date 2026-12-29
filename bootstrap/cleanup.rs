// SPDX-License-Identifier: GPL-3.0-only
//! A defer stores snapshots in a one-shot closure or future. Each exit
//! executes only the actions in scopes it actually leaves. No blocking
//! executor, runtime stack or process-global registry is needed.
use super::super::inference::Id;
use super::super::ir::{Exit, ExitKind, Value};
#[cfg(rv_scanner)]
use super::super::scanner::{cleanup_code, rv_defer_statement as defer_statement};
use super::{ClosureMode, FlowOp, LoopKind, Parser, Result, Scope};
use std::sync::Arc;

#[cfg(not(rv_scanner))]
fn defer_statement(
    first: String, site: u64, synchronous: bool,
    mut read: impl FnMut(bool) -> Result<(String, String)>,
) -> Result<String> {
    if first == ";" || first == "}" { return Err("defer needs an expression or a block".into()); }
    let expression = first != "{";
    let (setup, body) = read(expression)?;
    Ok(deferred_code(site, setup, body, expression, synchronous))
}

#[cfg(not(rv_scanner))]
fn deferred_code(site: u64, setup: String, body: String, expression: bool, synchronous: bool) -> String {
    let body = if expression { format!("{{ {body} }}") } else { body };
    let callable = if synchronous { "move || -> ()" } else { "async move" };
    format!("let __cleanup_{site} = {{ {setup}{callable} {body} }}; let __result_{site} = {{\n")
}

#[cfg(not(rv_scanner))]
fn cleanup_code(exit: &Exit, active: Arc<Vec<u64>>, synchronous: bool, value: Option<String>) -> String {
    use std::fmt::Write;
    let plan = exit.plan(&active);
    let tail = matches!(exit.kind, ExitKind::v_Tail);
    let call = if synchronous { "()" } else { ".await" };
    let mut code = String::new();
    if let Some(expr) = value {
        if !plan.preserve {
            return expr;
        }
        write!(code, "{{ let __exit = {expr}; ").unwrap();
    }
    for site in plan.actions {
        if tail {
            code.push_str("}; ");
        }
        write!(code, "let () = __cleanup_{site}{call}; ").unwrap();
        if tail {
            writeln!(code, "__result_{site}").unwrap();
        }
    }
    if plan.preserve && !tail {
        code.push_str("__exit }");
    }
    code
}

impl Scope {
    fn exit(&self, kind: ExitKind, block: usize, value: Option<Value>) -> Exit {
        Exit {
            kind,
            block,
            value,
            iteration: self.iteration_start,
            attempt: self.try_target.map_or(0, |(at, _)| at),
        }
    }

    fn render_exit(&self, exit: Exit, synchronous: bool, value: Option<String>) -> String {
        match &self.cleanup {
            Some(active) => cleanup_code(&exit, active.clone(), synchronous, value),
            None => value.unwrap_or_default(),
        }
    }

    pub(super) fn callable_scope(&self) -> Scope {
        let mut inner = self.clone();
        inner.loop_kind = LoopKind::Outside;
        inner.loop_target = None;
        inner.loop_value = 0;
        inner.try_target = None;
        inner.output_hint = None;
        inner.in_callback = true;
        inner.cleanup = None;
        inner.iteration_start = 0;
        inner
    }
}

impl Parser {
    pub(super) fn defer(
        &mut self,
        scope: &mut Scope,
        code: &mut String,
        site: usize,
    ) -> Result<()> {
        let token = self.words.as_slice().first().cloned().unwrap_or_default();
        let action = defer_statement(token, site as u64, self.synchronous, |expression| {
            let unit = self.declarations.typing.graph.atom("unit");
            let mut inner = scope.callable_scope();
            inner.return_type = unit;
            let captures = inner.begin_capture(ClosureMode::Stored, false);
            self.flow.push(FlowOp::v_Closure);
            let body = if expression {
                let first = self.words.pos;
                let expr = self.expression(&inner, 0)?;
                self.expect_expression(&inner, first, unit);
                self.expect(";")?;
                expr
            } else {
                let body = self.callable_body(inner, Some("()"))?;
                if self.at(";") { self.discard()?; }
                body
            };
            self.flow.close();
            Ok((self.cleanup_captures(scope, captures)?, body))
        })?;
        code.push_str(&action);
        Arc::make_mut(scope.cleanup.get_or_insert_with(Arc::default)).push(site as u64);
        Ok(())
    }

    pub(super) fn finish_block(&self, scope: &Scope, code: &mut String, block: usize) {
        if scope.cleanup.is_none() {
            return;
        }
        let value = Value {
            token: block,
            ty: scope.tail_type,
        };
        let exit = scope.exit(ExitKind::v_Tail, block, Some(value));
        code.push_str(&scope.render_exit(exit, self.synchronous, None));
    }

    pub(super) fn exit_actions(&self, scope: &Scope, kind: ExitKind, code: &mut String) {
        if scope.cleanup.is_none() {
            return;
        }
        code.push_str(&scope.render_exit(scope.exit(kind, 0, None), self.synchronous, None));
    }

    pub(super) fn transfer_value(
        &mut self,
        scope: &Scope,
        kind: ExitKind,
        token: usize,
        target: Id,
        value: String,
    ) -> String {
        let ty = self.expression_type(scope, token);
        let exit = scope.exit(kind, 0, Some(Value { token, ty }));
        if let Some(input) = exit.value {
            self.declarations
                .typing
                .graph
                .expect(input.token, target, input.ty);
        }
        scope.render_exit(exit, self.synchronous, Some(value))
    }
}
