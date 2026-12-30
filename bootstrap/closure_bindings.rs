// SPDX-License-Identifier: GPL-3.0-only
//! Borrow solved graph terms for RustV and return the span adjustment
//! used by both native and WebAssembly diagnostics.
use super::super::{
    inference::{root, Graph, Id},
    scanner::{
        rv_closure_position, rv_closure_results, rv_patch_closures, rv_register_closure,
        rv_ClosureRequest as Request, rv_ClosureShape, RvList,
    },
};
use super::{standard, Model};

#[derive(Default)]
pub(crate) struct Inputs {
    pending: Option<RvList<Request>>,
    resolved: Option<RvList<String>>,
}

impl Inputs {
    pub(crate) fn register(
        &mut self,
        id: Id,
        patterns: Vec<String>,
        tupled: bool,
        synchronous: bool,
    ) -> String {
        let pending = self.pending.take().unwrap_or_else(|| RvList::new(Vec::new()));
        let (pending, marker) = rv_register_closure(pending, Request {
            p_id: id, p_patterns: RvList::new(patterns), p_tupled: tupled, p_synchronous: synchronous,
        });
        self.pending = Some(pending);
        marker
    }

    pub(super) fn resolve(&mut self, model: &Model, graph: &Graph, links: &[Id]) {
        let Some(pending) = self.pending.take() else { return; };
        self.resolved = Some(rv_closure_results(
            pending, model.catalog().clone(),
            |id| {
                let Some(("fn", [args @ .., _])) = graph.parts(id) else { unreachable!() };
                RvList::new(args.to_vec())
            },
            |id| {
                let id = root(links, id);
                let (name, fields) = graph.parts(id)?;
                Some(rv_ClosureShape {
                    p_root: id, p_name: name.into(), p_count: fields.len() as u64,
                    p_parameter: graph.parameter_name(id).map(str::to_owned),
                })
            },
            |id, i| graph.parts(id).unwrap().1[i as usize],
            |name| standard::fields(&name).is_some(),
        ));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.resolved.as_ref().is_none_or(|rows| rows.as_slice().is_empty())
    }

    pub(crate) fn apply(&self, text: &mut String) -> Option<impl Fn(usize) -> usize> {
        if !text.contains('\0') { return None; }
        let resolved = self.resolved.as_ref()?;
        let (code, edits) = rv_patch_closures(std::mem::take(text), resolved.clone());
        *text = code;
        if edits.as_slice().is_empty() { return None; }
        Some(move |pos| rv_closure_position(edits.clone(), pos as u64) as usize)
    }
}
