// SPDX-License-Identifier: GPL-3.0-only
//! Keep the pending fragments in RustV. The search callback borrows
//! generated code so finding a child never copies the remaining input.
use super::super::{
    scanner::{
        rv_trace_borrows, rv_trace_closures, rv_trace_locations, rv_trace_mapping,
        rv_trace_named, rv_trace_origin, rv_trace_record,
        rv_TraceChunk as Chunk, RvList,
    },
    semantic_types::Inputs,
};
use super::{File, Sources, Span};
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

    pub(super) fn finish(mut self) -> Option<Chunk> {
        self.0.pop()
    }
}

// Portable backends share these immutable units. Retain just one table
// of base offsets, initialized on the first diagnostic or map request.
impl Sources {
    pub(super) fn locate(&self, code: &str) {
        self.locations.get_or_init(|| rv_trace_locations(self.files.len() as u64, |i, cursor| {
            let unit = &self.files[i as usize].unit.p_rendered;
            let gap = code[cursor as usize..].find(unit)?;
            Some((gap as u64, unit.len() as u64))
        }));
    }

    pub(super) fn origin(&self, start: usize, end: usize) -> Option<(&File, &Span, &str)> {
        let locations = self.locations.get()?;
        let (i, j) = rv_trace_origin(locations.clone(), start as u64, end as u64, |i, lo, hi| {
            let unit = &self.files[i as usize].unit;
            unit.p_rendered.get(lo as usize..hi as usize)?;
            Some(unit.p_spans.clone())
        })?;
        let file = &self.files[i as usize];
        let base = locations.as_slice()[i as usize]? as usize;
        Some((file, &file.unit.p_spans.as_slice()[j as usize],
              &file.unit.p_rendered[start - base..end - base]))
    }

    pub(crate) fn write_map(&mut self, code: &str) -> super::super::Result<()> {
        use std::io::Write;
        self.locate(code);
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for (file, location) in self.files.iter().zip(self.locations.get().unwrap().as_slice()) {
            let Some(base) = *location else { continue; };
            for &span in file.unit.p_spans.as_slice() {
                if let Some((a, b, start, end)) = rv_trace_mapping(
                    span, base, file.source.len() as u64,
                    |i| file.starts.get(i as usize).map(|&n| n as u64),
                ) {
                    writeln!(out, "{a} {b} {start} {end}").map_err(|e| e.to_string())?;
                }
            }
        }
        out.flush().map_err(|e| e.to_string())
    }
}
