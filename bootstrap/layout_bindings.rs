// SPDX-License-Identifier: GPL-3.0-only
//! Retain source locations and lend the declaration catalog to RustV.
//! Layout runs after header discovery so later files are visible.
use super::{variables, Types};
use super::super::scanner::{rv_layout_problem, rv_layout_site, rv_LayoutSite, RvList};

pub(super) struct Site {
    file: usize,
    offset: usize,
    declaration: rv_LayoutSite,
}

impl Types {
    pub fn layout_site(
        &mut self,
        item: &[String],
        file: usize,
        offset: usize,
        variants: impl Iterator<Item = String>,
    ) {
        let header = item[2..].split(|s| matches!(s.as_str(), "(" | "{" | "=")).next().unwrap();
        let parameters = variables(header).into_iter().map(str::to_owned).collect();
        let declaration = rv_layout_site(
            item[0].clone(), item[1].clone(), RvList::new(parameters), RvList::new(variants.collect()),
        );
        self.model.layouts.push(Site { file, offset, declaration });
    }

    pub fn layout_problem(&self) -> Option<(usize, usize, String)> {
        let sites = &self.model.layouts;
        if sites.is_empty() { return None; }
        let declarations = sites.iter().map(|site| site.declaration.clone()).collect();
        let (id, message) = rv_layout_problem(
            RvList::new(declarations),
            |name| self.model.catalog().p_aliases.as_map().get(&name).map(|(_, shape)| shape.clone()),
            |target| self.model.functions.get(&target).map(|header| RvList::new(header.params.clone())),
        )?;
        let site = &sites[id as usize];
        Some((site.file, site.offset, message))
    }
}
