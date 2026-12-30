// SPDX-License-Identifier: GPL-3.0-only
//! Pass scope edits to RustV. Read lookups borrow the table and key.
use super::{
    inference::Id,
    parser::Binding,
    scanner::{rv_capture_locals, rv_edit_local, rv_LocalEdit as Edit, rv_ScopeLocal as Local, RvMap},
};

type Table = RvMap<String, Local>;

#[derive(Clone, Default)]
pub(super) struct Locals(Option<Table>);

impl Locals {
    pub fn lookup(&self, name: &str) -> Option<&Local> {
        self.0.as_ref()?.as_map().get(name)
    }

    pub fn read(&self, name: &str) -> (Option<Binding>, Id, u64) {
        let Some(slot) = self.lookup(name) else { return (None, 0, 0) };
        (slot.p_binding, slot.p_ty.unwrap_or_default(), slot.p_declared)
    }

    pub fn ty(&self, name: &str) -> Option<&Id> {
        self.lookup(name)?.p_ty.as_ref()
    }

    pub fn get(&self, name: &str) -> Option<&Binding> {
        self.lookup(name)?.p_binding.as_ref()
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    // Move the map across the boundary. Only child scopes share it.
    fn edit(&mut self, name: String, edit: Edit) -> (Option<Binding>, Id) {
        let table = self.0.take().unwrap_or_else(Table::new);
        let (table, prior, ty) = rv_edit_local(table, name, edit);
        self.0 = Some(table);
        (prior, ty)
    }

    pub fn define(&mut self, name: String, kind: Binding, ty: Id) -> Option<Binding> {
        self.define_at(name, kind, ty, 0)
    }

    pub fn define_at(&mut self, name: String, kind: Binding, ty: Id, at: usize) -> Option<Binding> {
        self.edit(name, Edit::v_Define(kind, ty, at as u64)).0
    }

    pub fn bind(&mut self, name: String, kind: Binding) -> Option<Binding> {
        self.edit(name, Edit::v_Bind(kind)).0
    }

    pub fn mark_local(&mut self, name: &str, at: usize) {
        self.edit(name.to_owned(), Edit::v_Mark(at as u64));
    }

    pub fn infer(&mut self, name: &str, ty: Id) -> Id {
        self.edit(name.to_owned(), Edit::v_Infer(ty)).1
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.iter().flat_map(Table::entries)
            .filter(|(_, slot)| slot.p_binding.is_some())
            .map(|(name, _)| name)
    }

    pub fn table(&self) -> Table {
        self.0.clone().unwrap_or_else(Table::new)
    }

    pub fn capture(&mut self, action: bool, writable: bool) {
        self.0 = self.0.take().map(|table| rv_capture_locals(table, action, writable));
    }
}
