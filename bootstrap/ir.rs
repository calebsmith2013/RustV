// SPDX-License-Identifier: GPL-3.0-only
//! Typed instructions shared by source checking and lowering.
//! An operand identifies a source expression and a type slot, never a
//! backend expression string. Slot zero still denotes an unknown host type.
use super::inference::Id;

#[cfg(rv_scanner)]
pub(super) use super::scanner::rv_Opcode as Op;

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

// Borrow no more than three bytes, with the same sentinel as text_byte_at.
// Stage parsers pass this fixed-size value across the RustV boundary.
#[cfg(rv_scanner)]
pub(super) fn operator_chars(word: &str) -> (u64, u64, u64) {
    match *word.as_bytes() {
        [a] => (a as u64, 256, 256),
        [a, b] => (a as u64, b as u64, 256),
        [a, b, c] => (a as u64, b as u64, c as u64),
        _ => (256, 256, 256),
    }
}

impl Instruction {
    pub fn binary(
        left: (usize, Id),
        token: &str,
        site: usize,
        right: (usize, Id),
    ) -> super::Result<Self> {
        let (op, update) = Self::decode(token)
            .ok_or_else(|| format!("unsupported operator `{token}`"))?;
        Ok(Self {
            op,
            site,
            update,
            left: Value {
                token: left.0,
                ty: left.1,
            },
            right: Value {
                token: right.0,
                ty: right.1,
            },
        })
    }

    #[cfg(rv_scanner)]
    pub fn decode(token: &str) -> Option<(Op, bool)> {
        super::scanner::rv_decode_operator(operator_chars(token))
    }

    #[cfg(not(rv_scanner))]
    pub fn decode(token: &str) -> Option<(Op, bool)> {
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
                    _ => return None,
                };
                (kind, plain.is_some())
            }
        };
        Some((op, update))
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

// Scoped control transfers share one cleanup plan across targets. Save
// an exit value before running any user code that precedes the transfer.
#[cfg(rv_scanner)]
pub(super) use super::scanner::rv_ExitKind as ExitKind;

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy)]
pub(super) enum ExitKind {
    v_Return,
    v_Break,
    v_Continue,
    v_Propagate,
    v_Tail,
}

pub(super) struct Exit {
    pub kind: ExitKind,
    pub value: Option<Value>,
    pub block: usize,
    pub iteration: usize,
    pub attempt: usize,
}

#[derive(Default)]
pub(super) struct ExitPlan {
    pub actions: Vec<u64>,
    pub preserve: bool,
}

impl Exit {
    pub fn plan(&self, active: &std::sync::Arc<Vec<u64>>) -> ExitPlan {
        #[cfg(rv_scanner)]
        {
            super::scanner::cleanup_plan(self, active.clone())
        }
        #[cfg(not(rv_scanner))]
        {
            let boundary = match self.kind {
                ExitKind::v_Return => 0,
                ExitKind::v_Break | ExitKind::v_Continue => self.iteration,
                ExitKind::v_Propagate => self.attempt,
                ExitKind::v_Tail => self.block,
            };
            let actions: Vec<_> = active
                .iter()
                .rev()
                .copied()
                .take_while(|&site| site >= boundary as u64)
                .collect();
            ExitPlan {
                preserve: self.value.is_some() && !actions.is_empty(),
                actions,
            }
        }
    }
}

// Calls stream arguments to the checker in evaluation order. Retain their
// parameter positions even when source labels change the final order. A
// unary intrinsic can be specialized using its concrete input and result.
pub(super) struct Call {
    pub site: usize,
    pub result: Value,
    pub count: usize,
    pub unary: Option<Value>,
    pub library_direct: Option<bool>,
}

pub(super) struct Argument {
    pub parameter: usize,
    pub expected: Id,
    pub actual: Value,
}

#[cfg(rv_scanner)]
pub(super) use super::scanner::rv_Invocation as Invocation;

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
#[allow(non_camel_case_types)]
pub(super) enum Invocation {
    v_Widen,
    v_Scalar,
    v_Plain,
    v_Direct,
    v_Indirect,
}

pub(super) struct CallPlan {
    pub invoke: Invocation,
    pub conversion: Option<super::integers::Integer>,
}

impl Call {
    pub fn new(site: usize, result: Value) -> Self {
        Self {
            site,
            result,
            count: 0,
            unary: None,
            library_direct: None,
        }
    }

    // Only plain prelude calls are eligible. Preserve explicit type
    // arguments, default wrappers, module lookups and user shadowing.
    fn conversion(
        &self,
        graph: &super::inference::Graph,
        target: &str,
    ) -> Option<(super::integers::Integer, super::integers::Integer)> {
        use super::integers::Integer;
        let name = target.strip_prefix("rv_to_")?;
        let input = self.unary?;
        let ("option", [inner]) = graph.parts(self.result.ty)? else {
            return None;
        };
        let (output, []) = graph.parts(*inner)? else {
            return None;
        };
        if name != output {
            return None;
        }
        let (from, []) = graph.parts(input.ty)? else {
            return None;
        };
        Some((Integer::named(from)?, Integer::named(output)?))
    }

    pub fn plan(
        &self,
        graph: &super::inference::Graph,
        builtin: Option<&str>,
        scalar: bool,
        synchronous: bool,
        direct: bool,
    ) -> CallPlan {
        let conversion = builtin.and_then(|name| self.conversion(graph, name));
        #[cfg(rv_scanner)]
        let invoke = {
            use super::scanner::{rv_CallInteger as Kind, rv_plan_call};
            let kind = |ty: super::integers::Integer| {
                if ty.signed {
                    Kind::v_Signed(ty.bits.into())
                } else {
                    Kind::v_Unsigned(ty.bits.into())
                }
            };
            let (input, output) = conversion
                .map_or((Kind::v_Unknown, Kind::v_Unknown), |(a, b)| {
                    (kind(a), kind(b))
                });
            rv_plan_call(input, output, scalar, synchronous, direct)
        };
        #[cfg(not(rv_scanner))]
        let invoke = {
            use Invocation::*;
            if conversion.is_some_and(|(a, b)| {
                let (lo, hi) = a.bounds();
                let (min, max) = b.bounds();
                min <= lo && hi <= max
            }) {
                v_Widen
            } else if scalar {
                v_Scalar
            } else if synchronous {
                v_Plain
            } else if direct {
                v_Direct
            } else {
                v_Indirect
            }
        };
        CallPlan {
            invoke,
            conversion: conversion.map(|(_, output)| output),
        }
    }
}

// Method dispatch keeps the receiver, declaration and result together. The
// generated RustV value is borrowed throughout argument parsing so nested
// calls cannot accidentally pick up a pending method from the outer call.
#[cfg(rv_scanner)]
use super::scanner::{rv_MethodCall as MethodCall, rv_CheckedMethod as CheckedMethod,
    rv_MethodInput as MethodInput, rv_method_input, rv_method_receiver, rv_check_method,
    rv_method_expression};

#[cfg(not(rv_scanner))]
struct MethodCall {
    p_site: u64,
    p_receiver_site: u64,
    p_receiver: Id,
    p_expected_receiver: Id,
    p_output: Id,
    p_parameters: Vec<Id>,
    p_pending: Id,
    p_arity: u64,
    p_associated: bool,
}

#[cfg(not(rv_scanner))]
struct CheckedMethod {
    p_call: MethodCall,
    p_defaults: bool,
    p_snapshot: bool,
    p_synchronous: bool,
}

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
enum MethodInput { v_Opaque, v_Known(Id), v_Project(Id, u64) }

pub(super) struct Method(MethodCall);
pub(super) struct MethodPlan(CheckedMethod);

impl Method {
    pub fn new(
        site: usize, receiver: Value, signature: &mut super::semantic_types::Interface,
        arity: usize, associated: bool,
    ) -> Self {
        let inputs = std::mem::take(&mut signature.inputs);
        #[cfg(rv_scanner)]
        let inputs = super::scanner::RvList::new(inputs);
        Self(MethodCall {
            p_site: site as u64, p_receiver_site: receiver.token as u64, p_receiver: receiver.ty,
            p_expected_receiver: signature.receiver, p_output: signature.output,
            p_parameters: inputs, p_pending: signature.pending, p_arity: arity as u64,
            p_associated: associated,
        })
    }

    pub fn start(&self, graph: &mut super::inference::Graph) -> Call {
        let call = &self.0;
        #[cfg(rv_scanner)]
        let relation = rv_method_receiver(call.clone());
        #[cfg(not(rv_scanner))]
        let relation = (call.p_receiver != 0 && call.p_expected_receiver != 0
            && call.p_receiver != call.p_expected_receiver && call.p_pending == 0)
            .then_some((call.p_site, call.p_expected_receiver, call.p_receiver));
        if let Some((pos, expected, actual)) = relation {
            graph.expect(pos as usize, expected, actual);
        }
        Call::new(call.p_site as usize,
            Value { token: call.p_receiver_site as usize, ty: call.p_output })
    }

    pub fn input(&self, graph: &mut super::inference::Graph, pos: usize, index: usize) -> Id {
        #[cfg(rv_scanner)]
        let input = rv_method_input(self.0.clone(), index as u64);
        #[cfg(not(rv_scanner))]
        let input = if index as u64 >= self.0.p_arity {
            MethodInput::v_Opaque
        } else if self.0.p_pending != 0 {
            MethodInput::v_Project(self.0.p_pending, index as u64)
        } else {
            self.0.p_parameters.get(index).copied().filter(|ty| *ty != 0)
                .map_or(MethodInput::v_Opaque, MethodInput::v_Known)
        };
        match input {
            MethodInput::v_Known(id) => id,
            MethodInput::v_Project(id, n) => graph.project(pos, id, super::inference::Projection::Input(n as usize)),
            MethodInput::v_Opaque => 0,
        }
    }

    pub fn check(self, supplied: usize, defaults: bool, setup: bool, synchronous: bool) -> Option<MethodPlan> {
        #[cfg(rv_scanner)]
        { rv_check_method(self.0, supplied as u64, defaults, setup, synchronous).map(MethodPlan) }
        #[cfg(not(rv_scanner))]
        {
            if self.0.p_arity != supplied as u64 { return None; }
            Some(MethodPlan(CheckedMethod {
                p_snapshot: setup && !self.0.p_associated, p_call: self.0,
                p_defaults: defaults, p_synchronous: synchronous,
            }))
        }
    }
}

impl MethodPlan {
    pub fn render(self, receiver: String, name: &str, types: String, arguments: String,
        setup: String, site: Option<usize>) -> String {
        #[cfg(rv_scanner)]
        {
            rv_method_expression(self.0, receiver, name.to_owned(), types, arguments, setup,
                site.map_or(0, |n| (n + 1) as u64))
        }
        #[cfg(not(rv_scanner))]
        {
            let base = if self.0.p_snapshot { "__receiver" } else { &receiver };
            let path = if self.0.p_call.p_associated { format!("{base}::") } else { format!("({base}).") };
            let prefix = if self.0.p_defaults { "__defaults_" } else { "" };
            let mut call = format!("{path}{prefix}rv_{name}{types}({arguments})");
            if let Some(i) = site {
                call = format!("rustv_std::trace::located(&__RUSTV_SITES[{i}], {call})");
            }
            if !self.0.p_synchronous { call = format!("Box::pin({call}).await"); }
            if self.0.p_snapshot {
                format!("{{ let __receiver = {receiver}; {setup}{call} }}")
            } else if setup.is_empty() {
                call
            } else {
                format!("{{ {setup}{call} }}")
            }
        }
    }
}
