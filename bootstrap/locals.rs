// SPDX-License-Identifier: GPL-3.0-only
//! Lexical environments for blocks, closures and pattern bindings.
//! A pattern's type can be known before its name enters the scope.
//! Likewise a local from the host can have no RustV type yet.
use super::{inference::Id, parser::Binding};
use std::{collections::HashMap, rc::Rc};

#[derive(Clone, Default)]
pub(super) struct Local {
    pub binding: Option<Binding>,
    pub ty: Option<Id>,
}

#[derive(Clone)]
enum Table {
    Small(Vec<(String, Local)>),
    Large(HashMap<String, Local>),
}

impl Default for Table {
    fn default() -> Self {
        Self::Small(Vec::new())
    }
}

#[derive(Clone, Default)]
pub(super) struct Locals(Rc<Table>);

impl Locals {
    pub fn lookup(&self, name: &str) -> Option<&Local> {
        match self.0.as_ref() {
            Table::Small(entries) => entries
                .iter()
                .rev()
                .find(|(key, _)| key == name)
                .map(|(_, v)| v),
            Table::Large(map) => map.get(name),
        }
    }

    pub fn ty(&self, name: &str) -> Option<&Id> {
        self.lookup(name)?.ty.as_ref()
    }

    pub fn get(&self, name: &str) -> Option<&Binding> {
        self.lookup(name)?.binding.as_ref()
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    fn slot(&mut self, name: String) -> &mut Local {
        let table = Rc::make_mut(&mut self.0);
        if let Table::Small(entries) = table {
            if entries.len() == 12 {
                *table = Table::Large(std::mem::take(entries).into_iter().collect());
            }
        }
        match table {
            Table::Small(entries) => {
                if let Some(pos) = entries.iter().rposition(|(key, _)| key == &name) {
                    return &mut entries[pos].1;
                }
                entries.push((name, Local::default()));
                &mut entries.last_mut().unwrap().1
            }
            Table::Large(map) => map.entry(name).or_default(),
        }
    }

    pub fn define(&mut self, name: String, kind: Binding, ty: Id) -> Option<Binding> {
        let slot = self.slot(name);
        slot.ty = (ty != 0).then_some(ty);
        slot.binding.replace(kind)
    }

    pub fn bind(&mut self, name: String, kind: Binding) -> Option<Binding> {
        self.slot(name).binding.replace(kind)
    }

    pub fn infer(&mut self, name: &str, ty: Id) -> Id {
        *self.slot(name.to_owned()).ty.get_or_insert(ty)
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        let (slice, map) = match self.0.as_ref() {
            Table::Small(entries) => (entries.as_slice(), None),
            Table::Large(map) => (&[][..], Some(map)),
        };
        slice
            .iter()
            .map(|(k, v)| (k, v))
            .chain(map.into_iter().flatten())
            .filter(|(_, v)| v.binding.is_some())
            .map(|(k, _)| k)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Binding> {
        let (slice, map) = match Rc::make_mut(&mut self.0) {
            Table::Small(entries) => (entries.as_mut_slice(), None),
            Table::Large(map) => (&mut [][..], Some(map)),
        };
        slice
            .iter_mut()
            .map(|(_, v)| v)
            .chain(map.into_iter().flat_map(HashMap::values_mut))
            .filter_map(|v| v.binding.as_mut())
    }
}
