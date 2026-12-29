// SPDX-License-Identifier: GPL-3.0-only
//! Structured exits and implicit unit values. Keep the seed independent of
//! compiler/flow.rv. Every index in the result identifies a closing event.
use super::inference::{Graph, Id};

#[cfg(rv_scanner)]
use super::scanner::{self, rv_FlowCheck as Check, RvList};
#[cfg(rv_scanner)]
pub(super) use super::scanner::rv_FlowAction as Action;

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    v_Block,
    v_Choice,
    v_Guard,
    v_Optional,
    v_Fallback,
    v_Repeat,
    v_Iterate,
    v_Attempt,
    v_Closure,
    v_Stop,
    v_BreakLoop,
    v_Propagate,
    v_Tail,
    v_Close,
}

#[cfg(not(rv_scanner))]
fn flow_fallthrough(actions: Vec<Action>) -> Vec<u64> {
    use Action::*;
    struct Frame {
        kind: Action,
        normal: bool,
        breaks: bool,
        escapes: bool,
        tail: bool,
    }
    let mut stack: Vec<Frame> = Vec::new();
    let mut checks = Vec::new();
    for (index, op) in actions.into_iter().enumerate() {
        match op {
            v_Close => {
                let Some(mut child) = stack.pop() else {
                    continue;
                };
                if child.normal
                    && (child.kind == v_Fallback || child.kind == v_Block && !child.tail)
                {
                    checks.push(index as u64);
                }
                let Some(parent) = stack.last_mut() else {
                    continue;
                };
                match child.kind {
                    v_Closure => continue,
                    v_Repeat | v_Iterate => {
                        child.normal = child.kind == v_Iterate || child.breaks;
                        child.breaks = false;
                    }
                    v_Optional | v_Fallback => child.normal = true,
                    v_Attempt => {
                        child.normal |= child.escapes;
                        child.escapes = false;
                    }
                    _ => (),
                }
                parent.breaks |= child.breaks;
                parent.escapes |= child.escapes;
                if parent.kind == v_Choice {
                    parent.normal |= child.normal && child.kind != v_Guard;
                } else {
                    parent.normal &= child.normal;
                }
            }
            v_Stop | v_BreakLoop | v_Propagate | v_Tail => {
                let Some(frame) = stack.last_mut() else {
                    continue;
                };
                match op {
                    v_Propagate => frame.escapes = true,
                    v_Tail => frame.tail = true,
                    _ => {
                        frame.breaks |= op == v_BreakLoop;
                        frame.normal = false;
                    }
                }
            }
            kind => stack.push(Frame {
                kind,
                normal: kind != v_Choice,
                breaks: false,
                escapes: false,
                tail: false,
            }),
        }
    }
    checks
}

#[cfg(not(rv_scanner))]
enum Check {
    Tail(usize, Id, Id),
    Fallback(usize),
}

#[derive(Default)]
pub(super) struct Flow {
    actions: Vec<Action>,
    checks: Vec<(u64, Check)>,
    discarded: Option<(usize, Id)>,
}

impl Flow {
    pub fn push(&mut self, op: Action) {
        self.actions.push(op);
    }
    pub fn close(&mut self) {
        self.push(Action::v_Close);
    }

    pub fn discard(&mut self, semicolon: usize, value: Id) {
        self.discarded = Some((semicolon, value));
    }

    #[cfg(rv_scanner)]
    pub fn block(&mut self, pos: usize, output: Id) {
        let discarded = self.discarded.take().map(|(end, value)| (end as u64, value));
        if let Some(check) = scanner::rv_flow_tail(pos as u64, output, discarded) {
            self.checks.push((self.actions.len() as u64, check));
        }
        self.close();
    }

    #[cfg(not(rv_scanner))]
    pub fn block(&mut self, pos: usize, output: Id) {
        let discarded = self.discarded.take()
            .filter(|(end, _)| end + 1 == pos)
            .map_or(0, |(_, value)| value);
        if output != 0 {
            self.checks
                .push((self.actions.len() as u64, Check::Tail(pos, output, discarded)));
        }
        self.close();
    }

    pub fn fallback(&mut self, pos: usize) {
        #[cfg(rv_scanner)]
        let check = Check::v_Fallback(pos as u64);
        #[cfg(not(rv_scanner))]
        let check = Check::Fallback(pos);
        self.checks.push((self.actions.len() as u64, check));
        self.close();
    }

    #[cfg(rv_scanner)]
    pub fn validate(self, graph: &mut Graph) {
        use scanner::rv_FlowEffect::*;
        scanner::rv_flow_checks(RvList::new(self.actions), RvList::new(self.checks), |effect| match effect {
            v_Unit(pos, output, discarded) => graph.implicit_unit(pos as usize, output, discarded),
            v_LetElse(pos, message) => graph.note(pos as usize, "E0308", message),
        });
    }

    #[cfg(not(rv_scanner))]
    pub fn validate(self, graph: &mut Graph) {
        if self.checks.is_empty() {
            return;
        }
        let mut implicit = flow_fallthrough(self.actions).into_iter().peekable();
        for (step, check) in self.checks {
            while implicit.next_if(|&n| n < step).is_some() {}
            if implicit.next_if_eq(&step).is_none() {
                continue;
            }
            match check {
                Check::Tail(pos, output, discarded) => graph.implicit_unit(pos, output, discarded),
                Check::Fallback(pos) => graph.note(pos, "E0308",
                    "the else block of a let binding must exit with return, break, continue or a diverging expression".into()),
            }
        }
    }
}
