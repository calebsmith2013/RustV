// SPDX-License-Identifier: GPL-3.0-only
//! Keep the pending fragments in RustV. The search callback borrows
//! generated code so finding a child never copies the remaining input.
use super::super::{
    scanner::{
        rv_trace_borrows, rv_trace_closures, rv_trace_named, rv_trace_record,
        rv_TraceChunk as Chunk, RvList,
    },
    semantic_types::Inputs,
};
use super::{Fragment, Span};
use std::ops::Range;

#[derive(Default)]
pub(crate) struct Trace(Vec<Chunk>);

impl Trace {
    fn take(&mut self) -> RvList<Chunk> {
        RvList::new(std::mem::take(&mut self.0))
    }

    pub(crate) fn record(&mut self, tokens: Range<usize>, text: &str) {
        let Some((first, spans)) = rv_trace_record(
            self.0.len() as u64, tokens.start as u64, tokens.end as u64, text.len() as u64,
            |i| self.0[i as usize].p_spans.as_slice().last().unwrap().p_first,
            |i, at| {
                let part = &self.0[i as usize];
                let skip = text[at as usize..].find(&part.p_rendered)?;
                Some((skip as u64, part.p_rendered.len() as u64, part.p_spans.clone()))
            },
        ) else { return; };
        self.0.truncate(first as usize);
        self.0.push(Chunk { p_rendered: text.into(), p_spans: spans });
    }

    pub(crate) fn borrow_arguments(&mut self, first: usize, output: &str) {
        self.0 = rv_trace_borrows(self.take(), first as u64, output.into()).into_vec();
    }

    pub(crate) fn named_arguments(
        &mut self, tokens: Range<usize>, order: &[usize], setup: &str, values: &[String],
    ) {
        self.0 = rv_trace_named(
            self.take(), tokens.start as u64, tokens.end as u64,
            RvList::new(order.iter().map(|&slot| slot as u64).collect()),
            setup.into(), RvList::new(values.to_vec()),
        ).into_vec();
    }

    pub(crate) fn resolve_inputs(&mut self, inputs: &Inputs) {
        if let Some(rows) = inputs.resolved() {
            self.0 = rv_trace_closures(self.take(), rows).into_vec();
        }
    }

    pub(super) fn finish(mut self) -> Option<Fragment> {
        let unit = self.0.pop()?;
        Some(Fragment {
            rendered: unit.p_rendered,
            spans: unit.p_spans.into_vec().into_iter().map(|span| Span {
                generated: span.p_start as usize..span.p_end as usize,
                tokens: span.p_first as usize..span.p_last as usize,
            }).collect(),
        })
    }
}
