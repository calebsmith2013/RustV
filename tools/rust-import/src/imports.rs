// SPDX-License-Identifier: GPL-3.0-only
use super::*;

// Return whether every branch names an accepted import. Collect explicit
// names even in mixed groups when translating selected functions.
fn visit(tree: &UseTree, prefix: &str, named: &mut impl FnMut(&str) -> bool) -> bool {
    match tree {
        UseTree::Path(p) => visit(&p.tree, &format!("{prefix}{}::", p.ident), named),
        UseTree::Group(g) => {
            let mut accepted = true;
            for item in &g.items {
                accepted &= visit(item, prefix, named);
            }
            accepted
        }
        UseTree::Name(n) => named(&format!("{prefix}{}", n.ident)),
        _ => false,
    }
}

pub(super) fn supported(item: &ItemUse) -> bool {
    item.attrs.is_empty()
        && visit(&item.tree, "", &mut |path| {
            matches!(
                path,
                "std::path::Path"
                    | "std::path::PathBuf"
                    | "std::ffi::OsStr"
                    | "std::ffi::OsString"
                    | "std::collections::BTreeMap"
                    | "std::collections::BTreeSet"
            )
        })
}

pub(super) struct Imports {
    btree_map: bool,
    btree_set: bool,
}

impl Imports {
    pub(super) fn collect(file: &syn::File) -> Self {
        let mut btree_map = false;
        let mut btree_set = false;
        for item in &file.items {
            if let Item::Use(u) = item {
                if u.attrs.is_empty() {
                    visit(&u.tree, "", &mut |path| {
                        btree_map |= path == "std::collections::BTreeMap";
                        btree_set |= path == "std::collections::BTreeSet";
                        true
                    });
                }
            }
        }
        Self {
            btree_map,
            btree_set,
        }
    }

    pub(super) fn is_btree_map(&self, path: &str, absolute: bool) -> bool {
        path == "std::collections::BTreeMap" || (self.btree_map && !absolute && path == "BTreeMap")
    }

    pub(super) fn is_btree_set(&self, path: &str, absolute: bool) -> bool {
        path == "std::collections::BTreeSet" || (self.btree_set && !absolute && path == "BTreeSet")
    }
}
