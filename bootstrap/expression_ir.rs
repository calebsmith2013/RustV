// SPDX-License-Identifier: GPL-3.0-only
//! Build a typed, postorder program before rendering an infix expression.
//! Each leaf and each surviving operation has exactly one use.
use super::super::{inference::Id, ir::{Instruction, Value}};
#[cfg(not(rv_scanner))]
use super::super::{inference::Graph, ir::{Checked, Op}};
use super::{infix_at, FlowOp, Parser, Result, Scope, PREFIX};

#[cfg(rv_scanner)]
use super::super::scanner::{
    rv_binary_link, rv_binary_terms, rv_binary_finish, rv_BinaryLink as Infix, rv_BinaryValue,
};

#[cfg(not(rv_scanner))]
fn binding(op: Op, minimum: u64) -> Option<(u64, bool, bool)> {
    use Op::*;
    let level = u64::from(super::operator_level(op));
    if level == 0 || level < minimum {
        return None;
    }
    Some((
        level,
        matches!(op, v_And | v_Or),
        matches!(op, v_Add | v_Subtract | v_Multiply | v_Divide | v_Remainder),
    ))
}

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
pub(super) struct Infix {
    site: usize,
    op: Op,
    level: u8,
    conditional: bool,
    located: bool,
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

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
struct Slot {
    value: Value,
    constant: Option<Literal>,
    index: u64,
    pending_literal: bool,
}

#[cfg(not(rv_scanner))]
impl Slot {
    // Only surviving constants need a spelling. A chain of constant
    // reductions can use the same leaf without formatting each prefix.
    #[cfg(not(rv_scanner))]
    fn materialize(self, values: &mut [String]) {
        if let (true, Some(value)) = (self.pending_literal, self.constant) {
            values[self.index as usize] = value.render();
        }
    }

    fn checked(self, op: Infix, right: Self, graph: &mut Graph) -> Checked {
        let instruction = Instruction {
            op: op.op,
            site: op.site,
            left: self.value,
            right: right.value,
            update: false,
        };
        graph.check_operation(instruction)
    }
}

impl Literal {
    #[cfg(rv_scanner)]
    fn from_source(parser: &Parser, first: usize, end: usize) -> Option<Self> {
        use super::super::scanner::{rv_operand_literal, shared_tokens};
        let previous = parser.folded.as_ref().map(|v| {
            (v.start as u64, v.end as u64, v.literal.width, v.literal.value)
        });
        let (width, value) = rv_operand_literal(
            shared_tokens(parser.words.all.clone()),
            first as u64,
            end as u64,
            previous,
        )?;
        Some(Self { width, value })
    }

    #[cfg(not(rv_scanner))]
    fn from_source(parser: &Parser, mut first: usize, mut end: usize) -> Option<Self> {
        use super::super::integers::Integer;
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

    #[cfg(not(rv_scanner))]
    fn evaluate(checked: &Checked, a: Option<Self>, b: Option<Self>) -> Option<Self> {
        let (a, b) = (a?, b?);
        let op = checked.instruction.op;
        let (width, value) = folded_literal(op, a.width, a.value, b.width, b.value)?;
        Some(Self { width, value })
    }

    #[cfg(not(rv_scanner))]
    fn render(self) -> String {
        literal_expression(self.width, self.value)
    }
}

#[cfg(not(rv_scanner))]
fn folded_literal(op: Op, width: u64, a: u64, right: u64, b: u64) -> Option<(u64, u64)> {
    use Op::*;
    let value = fold(op, width, a, right, b)?;
    let width = match op {
        v_Equal | v_Unequal | v_Less | v_LessEqual | v_Greater | v_GreaterEqual => 1,
        _ => width,
    };
    Some((width, value))
}

#[cfg(not(rv_scanner))]
fn literal_expression(width: u64, value: u64) -> String {
    if width == 1 {
        (value != 0).to_string()
    } else {
        format!("{value}u{width}")
    }
}

impl Parser {
    #[cfg(rv_scanner)]
    pub(super) fn infix(&self, minimum: u8) -> Option<Infix> {
        let (op, width) = infix_at(self.words.as_slice())?;
        rv_binary_link(self.words.pos as u64, op, width as u64, minimum.into())
    }

    #[cfg(rv_scanner)]
    fn operand(&mut self, scope: &Scope, token: usize) -> rv_BinaryValue {
        rv_BinaryValue {
            p_token: token as u64,
            p_ty: self.expression_type(scope, token),
            p_literal: Literal::from_source(self, token, self.words.pos).map(|v| (v.width, v.value)),
        }
    }

    #[cfg(rv_scanner)]
    pub(super) fn binary_tail(
        &mut self, scope: &Scope, first: usize, minimum: u8, lhs: String, op: Infix,
    ) -> Result<String> {
        let (optional, terms) = rv_binary_terms(lhs, self.operand(scope, first), op, |token, open| {
            if open { self.flow.push(FlowOp::v_Optional); }
            self.words.pos = token as usize;
            let rhs = self.expression(scope, PREFIX)?;
            Ok((rhs, self.operand(scope, token as usize), self.infix(minimum)))
        })?;
        if optional { self.flow.close(); }
        let graph = &mut self.declarations.typing.graph;
        let (sites, function) = (&mut self.runtime_sites, &self.runtime_function);
        let (text, ty, result) = rv_binary_finish(
            terms,
            |link, a, lhs, b, rhs| {
                graph.check_operation(Instruction {
                    op: link.p_op,
                    site: link.p_at as usize,
                    left: Value { token: a as usize, ty: lhs },
                    right: Value { token: b as usize, ty: rhs },
                    update: false,
                }).result
            },
            |at| Self::register_site(sites, function, at as usize).map_or(0, |n| n as u64 + 1),
        )?;
        self.save_result(first, ty, result.map(|(width, value)| Literal { width, value }));
        Ok(text)
    }

    #[cfg(not(rv_scanner))]
    fn arithmetic_site(&mut self, op: Infix) -> u64 {
        Self::record_arithmetic(&mut self.runtime_sites, &self.runtime_function, op)
    }

    #[cfg(not(rv_scanner))]
    fn record_arithmetic(
        sites: &mut Option<Vec<(usize, String)>>,
        function: &str,
        op: Infix,
    ) -> u64 {
        if op.located {
            Self::register_site(sites, function, op.site).map_or(0, |n| n as u64 + 1)
        } else { 0 }
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn infix(&self, minimum: u8) -> Option<Infix> {
        let (op, width) = infix_at(self.words.as_slice())?;
        let (level, conditional, located) = binding(op, minimum.into())?;
        Some(Infix {
            site: self.words.pos,
            op,
            level: level as u8,
            conditional,
            located,
            width,
        })
    }

    #[cfg(not(rv_scanner))]
    fn operand(&mut self, scope: &Scope, token: usize, index: u64) -> Slot {
        Slot {
            value: Value {
                token,
                ty: self.expression_type(scope, token),
            },
            constant: Literal::from_source(self, token, self.words.pos),
            index,
            pending_literal: false,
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

    #[cfg(not(rv_scanner))]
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
            if !optional && op.conditional {
                optional = true;
                self.flow.push(FlowOp::v_Optional);
            }
            self.words.pos += op.width;
            let token = self.words.pos;
            let rhs = self.expression(scope, PREFIX)?;
            let right = self.operand(scope, token, input.index + 1);
            let next = self.infix(minimum);
            // A single operation goes through exactly the same checker
            // and optimizer without allocating a schedule or program.
            if next.is_none() && operators.is_empty() {
                if optional {
                    self.flow.close();
                }
                let checked = input.checked(op, right, &mut self.declarations.typing.graph);
                let literal = Literal::evaluate(&checked, input.constant, right.constant);
                self.save_result(first, checked.result, literal);
                return Ok(match literal {
                    Some(x) => x.render(),
                    None => {
                        let site = self.arithmetic_site(op);
                        pair(text, checked.instruction.op, rhs, site)
                    }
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
        self.reduce_chain(first, slots, values, operators, levels)
    }

    #[cfg(not(rv_scanner))]
    fn reduce_chain(
        &mut self,
        first: usize,
        mut slots: Vec<Slot>,
        mut values: Vec<String>,
        operators: Vec<Infix>,
        levels: Vec<u64>,
    ) -> Result<String> {
        let mut program = Vec::with_capacity(operators.len());
        for (left, i) in reductions(levels) {
            let (left, i) = (left as usize, i as usize);
            let (a, b) = (slots[left], slots[i + 1]);
            let checked = a.checked(operators[i], b, &mut self.declarations.typing.graph);
            let constant = Literal::evaluate(&checked, a.constant, b.constant);
            let index = if constant.is_some() {
                left as u64
            } else {
                a.materialize(&mut values);
                b.materialize(&mut values);
                let index = (values.len() + program.len()) as u64;
                program.push(Step {
                    p_op: checked.instruction.op,
                    p_left: a.index,
                    p_right: b.index,
                    p_site: self.arithmetic_site(operators[i]),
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
                pending_literal: constant.is_some(),
            };
        }
        self.save_result(first, slots[0].value.ty, slots[0].constant);
        if program.is_empty() {
            slots[0].materialize(&mut values);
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
    p_site: u64,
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
    if !(1..=64).contains(&width) {
        return None;
    }
    let limit = u64::MAX >> (64 - width);
    if a > limit {
        return None;
    }
    Some(match op {
        v_ShiftLeft if width > 1 && right == 64 => (a << (b % width)) & limit,
        v_ShiftRight if width > 1 && right == 64 => a >> (b % width),
        _ if width != right || b > limit => return None,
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

#[cfg(all(test, not(rv_scanner)))]
#[test]
fn folding_bounds() {
    for width in [0, 65, u64::MAX] {
        assert_eq!(fold(Op::v_ShiftRight, width, 1, 64, 0), None);
        assert_eq!(fold(Op::v_ShiftLeft, width, 1, 64, 1), None);
        assert_eq!(fold(Op::v_Add, width, 0, width, 0), None);
    }
    for width in [1, 8, 16, 32] {
        let n = 1 << width;
        assert_eq!(fold(Op::v_Equal, width, n, width, 0), None);
        assert_eq!(fold(Op::v_Equal, width, 0, width, n), None);
        assert_eq!(fold(Op::v_Equal, width, n - 1, width, n - 1), Some(1));
    }
    assert_eq!(fold(Op::v_ShiftLeft, 8, 1, 64, u64::MAX), Some(128));
}

#[cfg(not(rv_scanner))]
fn pair(lhs: String, op: Op, rhs: String, site: u64) -> String {
    emit(
        vec![lhs, rhs],
        vec![Step {
            p_op: op,
            p_left: 0,
            p_right: 1,
            p_site: site,
        }],
    )
}

#[cfg(not(rv_scanner))]
fn emit(values: Vec<String>, program: Vec<Step>) -> String {
    use Op::*;
    if values.is_empty() {
        return String::new();
    }
    let last = values.len() + program.len() - 1;
    let mut used = vec![false; last];
    for (i, step) in program.iter().enumerate() {
        for index in [step.p_left, step.p_right] {
            if index >= (values.len() + i) as u64 || std::mem::replace(&mut used[index as usize], true) {
                return String::new();
            }
        }
    }
    if used.iter().skip(values.len()).any(|&taken| !taken) {
        return String::new();
    }
    let mut code = String::new();
    let mut pending = vec![(last, 0)];
    while let Some((slot, phase)) = pending.pop() {
        if let Some(input) = values.get(slot) {
            code.push_str(input);
            continue;
        }
        let step = &program[slot - values.len()];
        let (op, left, right) = (step.p_op, step.p_left as usize, step.p_right as usize);
        if phase >= 2 {
            if step.p_site != 0 { code.push(')'); }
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
            if step.p_site != 0 {
                code.push_str(&format!("rustv_std::trace::located(&__RUSTV_SITES[{}],", step.p_site - 1));
            }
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
