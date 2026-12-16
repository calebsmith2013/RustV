// SPDX-License-Identifier: GPL-3.0-only
//! A defer stores snapshots in a one-shot closure or future. Each exit
//! executes only the actions in scopes it actually leaves. No blocking
//! executor, runtime stack or process-global registry is needed.
use super::super::inference::Id;
use super::super::ir::{Exit, ExitKind, ExitPlan, Value};
use super::{ClosureMode, FlowOp, LoopKind, Parser, Result, Scope};
use std::{fmt::Write, sync::Arc};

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

    fn plan(&self, exit: &Exit) -> ExitPlan {
        self.cleanup
            .as_ref()
            .map_or_else(ExitPlan::default, |active| exit.plan(active))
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
        let unit = self.declarations.typing.graph.atom("unit");
        let mut inner = scope.callable_scope();
        inner.return_type = unit;
        let captures = inner.begin_capture(ClosureMode::Stored, false);
        self.flow.push(FlowOp::v_Closure);
        let body = if self.at("{") {
            let body = self.callable_body(inner, Some("()"))?;
            if self.at(";") {
                self.discard()?;
            }
            body
        } else {
            if self.at(";") || self.at("}") {
                return Err("defer needs an expression or a block".into());
            }
            let first = self.words.pos;
            let expr = self.expression(&inner, 0)?;
            self.expect_expression(&inner, first, unit);
            self.expect(";")?;
            format!("{{ {expr} }}")
        };
        self.flow.close();
        let setup = self.cleanup_captures(scope, captures)?;
        let callable = if self.synchronous {
            "move || -> ()"
        } else {
            "async move"
        };
        writeln!(
            code,
            "let __cleanup_{site} = {{ {setup}{callable} {body} }}; let __result_{site} = {{"
        )
        .unwrap();
        Arc::make_mut(scope.cleanup.get_or_insert_with(Arc::default)).push(site as u64);
        Ok(())
    }

    fn execute(&self, code: &mut String, action: u64) {
        let call = if self.synchronous { "()" } else { ".await" };
        write!(code, "let () = __cleanup_{action}{call}; ").unwrap();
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
        for action in scope.plan(&exit).actions {
            code.push_str("}; ");
            self.execute(code, action);
            writeln!(code, "__result_{action}").unwrap();
        }
    }

    pub(super) fn exit_actions(&self, scope: &Scope, kind: ExitKind, code: &mut String) {
        if scope.cleanup.is_none() {
            return;
        }
        for action in scope.plan(&scope.exit(kind, 0, None)).actions {
            self.execute(code, action);
        }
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
        let plan = scope.plan(&exit);
        if !plan.preserve {
            return value;
        }
        let mut code = format!("{{ let __exit = {value}; ");
        for action in plan.actions {
            self.execute(&mut code, action);
        }
        code.push_str("__exit }");
        code
    }

    pub(super) fn propagate_with_cleanup(&self, scope: &Scope, value: &str) -> String {
        // Keep Cargo result error conversions on the outgoing branch.
        let convert = scope.try_target.is_none() && !self.external.is_empty();
        let param = if convert { "::<()>" } else { "" };
        let mut code = format!(
            "(match RvPropagate::branch{param}({value}) {{ Ok(next) => next, Err(exit) => {{ "
        );
        self.exit_actions(scope, ExitKind::v_Propagate, &mut code);
        if let Some((target, _)) = scope.try_target {
            write!(code, "break '__rv_try_{target} exit").unwrap();
        } else if convert {
            code.push_str("exit?; unreachable!()");
        } else {
            code.push_str("return exit");
        }
        code.push_str(" } })");
        code
    }
}
