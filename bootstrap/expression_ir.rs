// SPDX-License-Identifier: GPL-3.0-only
//! Build a typed, postorder program before rendering an infix expression.
//! Each leaf and each surviving operation has exactly one use.
use super::super::{
    inference::Id,
    integers::Integer,
    ir::{Checked, Instruction, Op, Value},
};
use super::{binary_operator, precedence, FlowOp, Parser, Result, Scope, PREFIX};

#[cfg(rv_scanner)]
use super::super::scanner::{
    binary_expression as emit, reductions, rv_BinaryStep as Step, rv_binary_pair as pair,
    rv_fold_operation as fold,
};

#[derive(Clone, Copy)]
pub(super) struct Infix {
    site: usize,
    op: Op,
    level: u8,
    width: usize,
}

#[derive(Clone, Copy)]
struct Literal {
    width: u64,
    value: u64,
}

pub(crate) struct Constant {
    start: usize,
    end: usize,
    literal: Literal,
}

#[derive(Clone, Copy)]
struct Slot {
    value: Value,
    constant: Option<Literal>,
    index: u64,
}

impl Slot {
    fn checked(self, op: Infix, right: Self, parser: &mut Parser) -> Checked {
        let instruction = Instruction {
            op: op.op,
            site: op.site,
            left: self.value,
            right: right.value,
            update: false,
        };
        parser
            .declarations
            .typing
            .graph
            .check_operation(instruction)
    }
}

impl Literal {
    fn from_source(parser: &Parser, mut first: usize, mut end: usize) -> Option<Self> {
        let words = &parser.words.all;
        if first >= end {
            return None;
        }
        // The last computed value can flow out through parentheses, but
        // never across a block, call, side effect or control transfer.
        while words[first] == "(" && end >= first + 3 && words[end - 1] == ")" {
            first += 1;
            end -= 1;
            if let Some(value) = &parser.folded {
                if value.start == first && value.end == end {
                    return Some(value.literal);
                }
            }
        }
        if first + 1 != end {
            return None;
        }
        let word = words[first].as_str();
        match word {
            "true" | "false" => Some(Self {
                width: 1,
                value: u64::from(word == "true"),
            }),
            _ if word.as_bytes().first()?.is_ascii_digit() => {
                if let Ok(value) = word.parse() {
                    return Some(Self { width: 64, value });
                }
                if super::super::literals::is_float(word) {
                    return None;
                }
                let (n, kind) = Integer::read(word, false).ok()?;
                (!kind.signed).then_some(Self {
                    width: kind.bits.into(),
                    value: n as u64,
                })
            }
            _ => None,
        }
    }

    fn evaluate(checked: &Checked, a: Option<Self>, b: Option<Self>) -> Option<Self> {
        let (a, b) = (a?, b?);
        let op = checked.instruction.op;
        let value = fold(op, a.width, a.value, b.width, b.value)?;
        use Op::*;
        let width = match op {
            v_Equal | v_Unequal | v_Less | v_LessEqual | v_Greater | v_GreaterEqual => 1,
            _ => a.width,
        };
        Some(Self { width, value })
    }

    fn render(self, text: &mut String) {
        use std::fmt::Write;
        text.clear();
        if self.width == 1 {
            text.push_str(if self.value == 0 { "false" } else { "true" });
        } else {
            write!(text, "{}u{}", self.value, self.width).unwrap();
        }
    }
}

impl Parser {
    pub(super) fn infix(&self, minimum: u8) -> Result<Option<Infix>> {
        let Some(token) = binary_operator(self.words.as_slice()) else {
            return Ok(None);
        };
        let level = precedence(token);
        if level == 0 || level < minimum {
            return Ok(None);
        }
        let (op, update) = Instruction::operator(token)?;
        debug_assert!(!update);
        let width = if matches!(token, "<<" | ">>" | ">=") {
            2
        } else {
            1
        };
        Ok(Some(Infix {
            site: self.words.pos,
            op,
            level,
            width,
        }))
    }

    fn operand(&mut self, scope: &Scope, token: usize, index: u64) -> Slot {
        Slot {
            value: Value {
                token,
                ty: self.expression_type(scope, token),
            },
            constant: Literal::from_source(self, token, self.words.pos),
            index,
        }
    }

    fn save_result(&mut self, token: usize, result: Id, literal: Option<Literal>) {
        let end = self.words.pos;
        self.declarations.typing.graph.remember(token, end, result);
        if let Some(literal) = literal {
            self.folded = Some(Constant {
                start: token,
                end,
                literal,
            });
        }
    }

    pub(super) fn binary_tail(
        &mut self,
        scope: &Scope,
        first: usize,
        minimum: u8,
        lhs: String,
        mut op: Infix,
    ) -> Result<String> {
        let mut slots = Vec::new();
        let mut values = Vec::new();
        let mut operators = Vec::new();
        let mut levels = Vec::new();
        let mut optional = false;
        let mut input = self.operand(scope, first, 0);
        let mut text = lhs;
        loop {
            if !optional && matches!(op.op, Op::v_And | Op::v_Or) {
                optional = true;
                self.flow.push(FlowOp::v_Optional);
            }
            self.words.pos += op.width;
            let token = self.words.pos;
            let rhs = self.expression(scope, PREFIX)?;
            let right = self.operand(scope, token, input.index + 1);
            let next = self.infix(minimum)?;
            // A single operation goes through exactly the same checker
            // and optimizer without allocating a schedule or program.
            if next.is_none() && operators.is_empty() {
                if optional {
                    self.flow.close();
                }
                let checked = input.checked(op, right, self);
                let literal = Literal::evaluate(&checked, input.constant, right.constant);
                self.save_result(first, checked.result, literal);
                return Ok(match literal {
                    Some(x) => {
                        x.render(&mut text);
                        text
                    }
                    None => pair(text, checked.instruction.op, rhs),
                });
            }
            slots.push(input);
            values.push(text);
            operators.push(op);
            levels.push(u64::from(op.level));
            let Some(next) = next else {
                slots.push(right);
                values.push(rhs);
                break;
            };
            input = right;
            text = rhs;
            op = next;
        }
        if optional {
            self.flow.close();
        }
        let mut program = Vec::with_capacity(operators.len());
        for (left, i) in reductions(levels) {
            let (left, i) = (left as usize, i as usize);
            let (a, b) = (slots[left], slots[i + 1]);
            let checked = a.checked(operators[i], b, self);
            let constant = Literal::evaluate(&checked, a.constant, b.constant);
            let index = if let Some(value) = constant {
                // Both subtrees were constant. Reuse their leftmost leaf.
                value.render(&mut values[left]);
                left as u64
            } else {
                let index = (values.len() + program.len()) as u64;
                program.push(Step {
                    p_op: checked.instruction.op,
                    p_left: a.index,
                    p_right: b.index,
                });
                index
            };
            slots[left] = Slot {
                value: Value {
                    token: a.value.token,
                    ty: checked.result,
                },
                constant,
                index,
            };
        }
        self.save_result(first, slots[0].value.ty, slots[0].constant);
        if program.is_empty() {
            return Ok(values.swap_remove(0));
        }
        Ok(emit(values, program))
    }
}

#[cfg(not(rv_scanner))]
struct Step {
    p_op: Op,
    p_left: u64,
    p_right: u64,
}

#[cfg(not(rv_scanner))]
fn reductions(levels: Vec<u64>) -> Vec<(u64, u64)> {
    let mut stack = Vec::<usize>::new();
    let mut result = Vec::with_capacity(levels.len());
    for (site, level) in levels.iter().copied().chain([0]).enumerate() {
        while let Some(&top) = stack.last() {
            if levels[top] < level {
                break;
            }
            stack.pop();
            let left = stack.last().map_or(0, |i| i + 1);
            result.push((left as u64, top as u64));
        }
        stack.push(site);
    }
    result
}

#[cfg(not(rv_scanner))]
fn fold(op: Op, width: u64, a: u64, right: u64, b: u64) -> Option<u64> {
    use Op::*;
    let limit = u64::MAX >> (64 - width);
    Some(match op {
        v_ShiftLeft if width > 1 && right == 64 => (a << (b % width)) & limit,
        v_ShiftRight if width > 1 && right == 64 => a >> (b % width),
        _ if width != right => return None,
        v_Equal => (a == b) as u64,
        v_Unequal => (a != b) as u64,
        v_And if width == 1 => a & b,
        v_Or if width == 1 => a | b,
        _ if width == 1 => return None,
        v_Add => a.checked_add(b).filter(|&v| v <= limit)?,
        v_Subtract => a.checked_sub(b)?,
        v_Multiply => a.checked_mul(b).filter(|&v| v <= limit)?,
        v_Divide => a.checked_div(b)?,
        v_Remainder => a.checked_rem(b)?,
        v_BitAnd => a & b,
        v_BitOr => a | b,
        v_BitXor => a ^ b,
        v_Less => (a < b) as u64,
        v_LessEqual => (a <= b) as u64,
        v_Greater => (a > b) as u64,
        v_GreaterEqual => (a >= b) as u64,
        _ => return None,
    })
}

#[cfg(not(rv_scanner))]
fn pair(lhs: String, op: Op, rhs: String) -> String {
    emit(
        vec![lhs, rhs],
        vec![Step {
            p_op: op,
            p_left: 0,
            p_right: 1,
        }],
    )
}

#[cfg(not(rv_scanner))]
fn emit(values: Vec<String>, program: Vec<Step>) -> String {
    use Op::*;
    let mut code = String::new();
    let mut pending = vec![(values.len() + program.len() - 1, 0)];
    while let Some((slot, phase)) = pending.pop() {
        if let Some(input) = values.get(slot) {
            code.push_str(input);
            continue;
        }
        let step = &program[slot - values.len()];
        let (op, left, right) = (step.p_op, step.p_left as usize, step.p_right as usize);
        if phase >= 2 {
            if phase == 3 || matches!(op, v_BitAnd | v_BitOr | v_BitXor) {
                code.push(')');
            }
            code.push(')');
        } else if phase == 1 {
            code.push_str(match op {
                v_Add | v_ShiftLeft | v_ShiftRight => ",",
                v_Subtract => " - ",
                v_Multiply => " * ",
                v_Divide => " / ",
                v_Remainder => " % ",
                v_BitAnd => " & RvInteger::bits(",
                v_BitOr => " | RvInteger::bits(",
                v_BitXor => " ^ RvInteger::bits(",
                v_And => " && ",
                v_Or => " || ",
                v_Equal => " == ",
                v_Unequal => " != ",
                v_Less => " < ",
                v_LessEqual => " <= ",
                v_Greater => " > ",
                v_GreaterEqual => " >= ",
                v_Store => unreachable!(),
            });
            pending.extend([(slot, 2), (right, 0)]);
        } else {
            if matches!(op, v_Equal | v_Unequal) {
                let empty = |i: usize| values.get(i).is_some_and(|s| s == "Option::None");
                let (a, b) = (empty(left), empty(right));
                if a && b {
                    code.push_str(if op == v_Equal { "true" } else { "false" });
                    continue;
                }
                if a || b {
                    code.push_str(if op == v_Equal {
                        "::core::option::Option::is_none(&("
                    } else {
                        "::core::option::Option::is_some(&("
                    });
                    pending.extend([(slot, 3), (if a { right } else { left }, 0)]);
                    continue;
                }
            }
            code.push_str(match op {
                v_Add => "RvAdd::rv_plus(",
                v_ShiftLeft => "RvInteger::rv_shift_left(",
                v_ShiftRight => "RvInteger::rv_shift_right(",
                _ => "(",
            });
            pending.extend([(slot, 1), (left, 0)]);
        }
    }
    code
}
