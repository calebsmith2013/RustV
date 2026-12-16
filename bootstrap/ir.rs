// SPDX-License-Identifier: GPL-3.0-only
//! Typed two-input instructions shared by source checking and lowering.
//! An operand identifies a source expression and a type slot, never a
//! backend expression string. Slot zero still denotes an unknown host type.
use super::inference::Id;

#[cfg(rv_scanner)]
pub(super) use super::scanner::{rv_Opcode as Op, rv_OperandRule as Rule};

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Op {
    v_Store,
    v_Add,
    v_Subtract,
    v_Multiply,
    v_Divide,
    v_Remainder,
    v_BitAnd,
    v_BitOr,
    v_BitXor,
    v_ShiftLeft,
    v_ShiftRight,
    v_And,
    v_Or,
    v_Equal,
    v_Unequal,
    v_Less,
    v_LessEqual,
    v_Greater,
    v_GreaterEqual,
}

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy)]
pub(super) enum Rule {
    v_Same,
    v_Logical,
    v_Equality,
    v_Ordering,
    v_Arithmetic,
    v_Sum,
    v_Append,
    v_Mask,
    v_Shift,
}

#[derive(Clone, Copy)]
pub(super) struct Value {
    pub token: usize,
    pub ty: Id,
}

#[derive(Clone, Copy)]
pub(super) struct Instruction {
    pub op: Op,
    pub site: usize,
    pub left: Value,
    pub right: Value,
    pub update: bool,
}

pub(super) struct Checked {
    pub instruction: Instruction,
    pub result: Id,
    pub snapshot: bool,
}

impl Instruction {
    pub fn binary(
        left: (usize, Id),
        token: &str,
        site: usize,
        right: (usize, Id),
    ) -> super::Result<Self> {
        use Op::*;
        let (op, update) = match token {
            "=" => (v_Store, true),
            "&&" => (v_And, false),
            "||" => (v_Or, false),
            "==" => (v_Equal, false),
            "!=" => (v_Unequal, false),
            "<" => (v_Less, false),
            "<=" => (v_LessEqual, false),
            ">" => (v_Greater, false),
            ">=" => (v_GreaterEqual, false),
            op => {
                let plain = op.strip_suffix('=');
                let kind = match plain.unwrap_or(op) {
                    "+" => v_Add,
                    "-" => v_Subtract,
                    "*" => v_Multiply,
                    "/" => v_Divide,
                    "%" => v_Remainder,
                    "&" => v_BitAnd,
                    "|" => v_BitOr,
                    "^" => v_BitXor,
                    "<<" => v_ShiftLeft,
                    ">>" => v_ShiftRight,
                    _ => return Err(format!("unsupported operator `{token}`")),
                };
                (kind, plain.is_some())
            }
        };
        Ok(Self {
            op,
            site,
            left: Value {
                token: left.0,
                ty: left.1,
            },
            right: Value {
                token: right.0,
                ty: right.1,
            },
            update,
        })
    }

    #[cfg(rv_scanner)]
    pub fn plan(self, tag: bool, scalar: bool) -> (Rule, bool) {
        let plan = super::scanner::rv_plan_operation(self.op, self.update, tag, scalar);
        (plan.p_rule, plan.p_snapshot)
    }

    #[cfg(not(rv_scanner))]
    pub fn plan(self, tag: bool, scalar: bool) -> (Rule, bool) {
        use Op::*;
        use Rule::*;
        let rule = match self.op {
            v_Store => v_Same,
            v_And | v_Or => v_Logical,
            v_Equal | v_Unequal if tag => v_Same,
            v_Equal | v_Unequal => v_Equality,
            v_Less | v_LessEqual | v_Greater | v_GreaterEqual => v_Ordering,
            v_Add if self.update => v_Append,
            v_Add => v_Sum,
            v_BitAnd | v_BitOr | v_BitXor => v_Mask,
            v_ShiftLeft | v_ShiftRight => v_Shift,
            v_Subtract | v_Multiply | v_Divide | v_Remainder => v_Arithmetic,
        };
        (rule, self.update && !scalar)
    }
}
