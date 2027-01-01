// SPDX-License-Identifier: GPL-3.0-only
//! Lend all token vectors to RustV together so forward references can
//! cross file boundaries. Keep the folded RustV values through emission.
use super::super::scanner::{
    rv_constant_declaration, rv_constant_expression, rv_constant_literal, rv_constant_type,
    rv_constant_layout, rv_length_number, rv_length_plan, rv_scalar_constant, rv_SourcePart,
    RvList, RvMap,
};
use super::{BTreeMap, Checked, Result, Source, Value, Values};

impl Value {
    pub(in super::super) fn ty(&self) -> String {
        rv_constant_type(self.clone())
    }

    pub(in super::super) fn literal(&self) -> String {
        rv_constant_literal(self.clone())
    }

    pub(in super::super) fn declaration(&self, name: &str) -> String {
        rv_constant_declaration(self.clone(), name.to_owned())
    }

    pub(in super::super) fn reference(&self, name: &str) -> String {
        rv_constant_expression(self.clone(), format!("c_{name}"))
    }
}

pub(in super::super) fn with_files<T>(sources: &mut [Source], read: impl FnOnce(RvList<RvList<String>>) -> T) -> T {
    let files = RvList::from_vec(
        sources
            .iter_mut()
            .map(|src| RvList::from_vec(std::mem::take(&mut src.words)))
            .collect(),
    );
    let result = read(files.clone());
    for (source, tokens) in sources.iter_mut().zip(files.into_vec()) {
        source.words = tokens.into_vec();
    }
    result
}

impl Source {
    // Each pass moves a retained token at most once. RustV selects
    // each range and the original position of every replacement.
    pub(in super::super) fn apply_layout(&mut self, parts: RvList<rv_SourcePart>) {
        let parts = parts.into_vec();
        if parts.is_empty() { return; }
        let Source { mut words, starts } = std::mem::take(self);
        self.words.reserve(words.len());
        self.starts.reserve(starts.len());
        for part in parts {
            match part {
                rv_SourcePart::v_Original(start, stop) => {
                    let span = start as usize..stop as usize;
                    self.words.extend(words[span.clone()].iter_mut().map(std::mem::take));
                    self.starts.extend_from_slice(&starts[span]);
                }
                rv_SourcePart::v_Token(at, word) => {
                    self.words.push(word);
                    self.starts.push(starts[at as usize]);
                }
            }
        }
    }
}

pub(in super::super) fn apply_layouts(sources: &mut [Source], plans: RvList<RvList<rv_SourcePart>>) {
    for (source, parts) in sources.iter_mut().zip(plans.into_vec()) {
        source.apply_layout(parts);
    }
}

pub(in super::super) fn fold(sources: &mut [Source]) -> Checked<Values> {
    let (values, plan) = with_files(sources, rv_constant_layout)
        .map_err(|(file, at, issue)| (file as usize, at as usize, issue))?;
    apply_layouts(sources, plan);
    Ok(values.into_map())
}

pub(in super::super) fn scalar(words: &[String], values: &Values) -> Result<Value> {
    let known = words
        .iter()
        .filter_map(|name| values.get(name).map(|value| (name.clone(), value.clone())))
        .collect::<BTreeMap<_, _>>();
    rv_scalar_constant(RvList::from_vec(words.to_vec()), RvMap::from(known))
}

pub(in super::super) fn array_length(words: &[String], values: &Values) -> Result<usize> {
    rv_length_number(scalar(words, values)).map(|n| n as usize)
}

pub(in super::super) fn fold_arrays(sources: &mut [Source]) -> Checked<Values> {
    let values = fold(sources)?;
    let plan = with_files(sources, |files| {
        rv_length_plan(files, |name| values.get(&name).cloned())
    }).map_err(|(file, at, issue)| (file as usize, at as usize, issue))?;
    apply_layouts(sources, plan);
    Ok(values)
}
