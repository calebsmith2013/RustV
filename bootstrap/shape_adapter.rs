// SPDX-License-Identifier: GPL-3.0-only
//! Borrow file imports and SDK metadata. The RustV parser returns the
//! same tree used by inference. Never re-enter the function catalog
//! while reading a standard signature.
use super::super::{inference::views, scanner::*};
use super::{standard, Imports, Shape};

// A signature can name its own record, so consult only the index of
// exported type names. Never recurse into a cached field or call layout.
pub(super) fn export(owner: String, member: String) -> rv_ShapeExport {
    let path = Some((owner.as_str(), member.as_str()));
    if let Some((_, item)) = views().iter().find(|(name, _)| name.split_once('.') == path) {
        rv_ShapeExport::v_View((*item).to_owned())
    } else if let Some(entry) = standard::library_type(&owner, &member) {
        rv_ShapeExport::v_Record(RvList::new(
            entry.defaults.iter().map(|&name| name.to_owned()).collect(),
        ))
    } else {
        rv_ShapeExport::v_Hidden
    }
}

struct Scope {
    words: RvList<String>,
    scope: rv_ShapeScope,
}

impl Scope {
    fn new(words: &[String], names: &[&str], imports: Option<&Imports>) -> Self {
        let parameters = names.iter().map(|&name| name.to_owned()).collect();
        let words = RvList::new(words.to_vec());
        let scope = rv_shape_scope(
            words.clone(), RvList::new(parameters), imports.is_none(),
            |prefix| imports?.get(&prefix).cloned(),
            export,
        );
        Self { words, scope }
    }
}

impl Default for Shape {
    fn default() -> Self { Self::v_Opaque }
}

impl Shape {
    pub(super) fn read(words: &[String], names: &[&str], imports: Option<&Imports>) -> Self {
        let input = Scope::new(words, names, imports);
        rv_declaration_shape(input.words, input.scope)
    }
}

pub(super) fn arguments(
    words: &[String],
    names: &[&str],
    imports: &Imports,
) -> (Vec<Shape>, Vec<(String, Shape)>) {
    let input = Scope::new(words, names, Some(imports));
    let parts = rv_trait_shapes(input.words, input.scope);
    let bindings = parts.p_bindings.into_vec().into_iter()
        .map(|part| (part.p_label, part.p_shape))
        .collect();
    (parts.p_arguments.into_vec(), bindings)
}

pub(super) fn constrained_shapes(
    words: &[String],
    names: &[&str],
    imports: &Imports,
    count: usize,
) -> Vec<(usize, Shape)> {
    let input = Scope::new(words, names, Some(imports));
    rv_constrained_shapes(input.words, input.scope, count as u64)
        .into_vec().into_iter().map(|(pos, shape)| (pos as usize, shape)).collect()
}
