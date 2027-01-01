// SPDX-License-Identifier: GPL-3.0-only
//! Source ownership travels with the resolved manifest graph. A package's
//! identity is its first path of dependency keys, independent of disk paths
//! and the order in which the compiler visits the source files.
use super::Result;
#[cfg(rv_scanner)]
use super::scanner;
use std::collections::BTreeMap;
#[cfg(any(not(rv_scanner), not(target_arch = "wasm32")))]
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Packages {
    pub owners: BTreeMap<PathBuf, String>,
    pub edges: BTreeMap<String, BTreeMap<String, String>>,
}

impl Packages {
    pub fn owner(&self, path: &Path) -> &str {
        if self.owners.is_empty() {
            return "";
        }
        self.owners
            .get(path)
            .or_else(|| {
                #[cfg(not(target_arch = "wasm32"))]
                if let Ok(path) = path.canonicalize() {
                    return self.owners.get(&path);
                }
                None
            })
            .map_or("", String::as_str)
    }

    #[cfg(rv_scanner)]
    pub fn modules<'a>(&self, mut files: impl Iterator<Item = (&'a Path, &'a str)>) -> Modules {
        let mut edges = self.edges.iter();
        let index = scanner::rv_package_index(
            || files.next().map(|(path, module)| (self.owner(path).into(), module.into())),
            || edges.next().map(|(owner, direct)| {
                let entries = direct.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                (owner.clone(), scanner::RvList::new(entries))
            }),
        );
        Modules { index }
    }

    #[cfg(not(rv_scanner))]
    pub fn modules<'a>(&self, files: impl Iterator<Item = (&'a Path, &'a str)>) -> Modules {
        let mut names = Modules::default();
        for (path, module) in files {
            if !module.is_empty() {
                names
                    .declaring
                    .entry(module.into())
                    .or_default()
                    .insert(self.owner(path).into());
            }
        }
        names
    }

    // Unqualified 0.0.9 imports can also reach transitive dependencies.
    // A sibling is visible only if this package actually depends on it.
    #[cfg(not(rv_scanner))]
    fn visible<'a>(&'a self, owner: &'a str) -> BTreeSet<&'a str> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![owner];
        while let Some(next) = pending.pop() {
            if seen.insert(next) {
                if let Some(edges) = self.edges.get(next) {
                    pending.extend(edges.values().map(String::as_str));
                }
            }
        }
        seen
    }
}

#[cfg_attr(not(rv_scanner), derive(Default))]
pub(super) struct Modules {
    #[cfg(rv_scanner)]
    index: scanner::rv_PackageIndex,
    #[cfg(not(rv_scanner))]
    declaring: BTreeMap<String, BTreeSet<String>>,
}

impl Modules {
    #[cfg(rv_scanner)]
    pub fn namespace(&self, owner: &str, module: &str) -> String {
        scanner::rv_package_label(self.index.clone(), owner.into(), module.into())
    }

    #[cfg(rv_scanner)]
    pub fn resolve(
        &self,
        _packages: &Packages,
        owner: &str,
        key: Option<&str>,
        module: &str,
    ) -> Result<String> {
        scanner::rv_package_resolve(
            self.index.clone(), owner.into(), key.map(str::to_owned), module.into(),
            |name| format!("{name:?}"),
        )
    }

    // Preserve the spelling of every unambiguous module, including its
    // existing generated names. Only coexisting modules need a qualifier.
    #[cfg(not(rv_scanner))]
    pub fn namespace(&self, owner: &str, module: &str) -> String {
        if !owner.is_empty()
            && self
                .declaring
                .get(module)
                .is_some_and(|owners| owners.len() > 1)
        {
            format!("{owner}.{module}")
        } else {
            module.into()
        }
    }

    #[cfg(not(rv_scanner))]
    pub fn resolve(
        &self,
        packages: &Packages,
        owner: &str,
        key: Option<&str>,
        module: &str,
    ) -> Result<String> {
        let candidates = self.declaring.get(module);
        if let Some(key) = key {
            let name = key.trim_matches('"');
            let target = packages
                .edges
                .get(owner)
                .and_then(|m| m.get(name))
                .ok_or_else(|| {
                    format!("unknown dependency {key}. Add a path for it under [dependencies]")
                })?;
            if !candidates.is_some_and(|sources| sources.contains(target)) {
                return Err(format!("dependency {key} has no module {module}"));
            }
            return Ok(self.namespace(target, module));
        }
        let Some(sources) = candidates else {
            // The binder supplies spelling suggestions for unknown imports.
            return Ok(module.into());
        };
        if sources.contains(owner) {
            return Ok(self.namespace(owner, module));
        }
        let visible = packages.visible(owner);
        let mut found = sources.iter().filter(|s| visible.contains(s.as_str()));
        let Some(target) = found.next() else {
            return Err(format!(
                "module {module} is outside this package's dependencies"
            ));
        };
        if found.next().is_some() {
            let options = packages
                .edges
                .get(owner)
                .into_iter()
                .flatten()
                .filter(|(_, package)| sources.contains(*package))
                .map(|(name, _)| {
                    format!(
                        "use local {}.{module} as alias;",
                        if super::modules::ident(name) {
                            name.to_owned()
                        } else {
                            format!("{name:?}")
                        }
                    )
                })
                .collect::<Vec<_>>();
            let help = if options.is_empty() {
                "declare a direct dependency and qualify the import".into()
            } else {
                options.join(" or ")
            };
            return Err(format!("ambiguous module {module}\n  = {help}"));
        }
        Ok(self.namespace(target, module))
    }
}

// A standalone playground project carries source attachments, with no
// filesystem manifests. Translate only module declarations and import
// paths after native validation, retaining each file's local spellings.
#[cfg(not(target_arch = "wasm32"))]
impl Packages {
    pub fn standalone(&self, sources: &mut [(&Path, String)]) -> Result<()> {
        if self.edges.is_empty() {
            return Ok(());
        }
        let mut headers = Vec::new();
        let mut used = BTreeSet::new();
        for (path, text) in sources.iter() {
            let mut starts = Vec::new();
            let words = super::lex(text, &mut starts)?;
            used.extend(words.iter().cloned());
            let module = match words.as_slice() {
                [keyword, name, ..] if keyword == "module" => name.clone(),
                _ => String::new(),
            };
            headers.push((*path, module, words, starts));
        }
        let scope = self.modules(headers.iter().map(|(p, m, ..)| (*p, m.as_str())));
        #[cfg(rv_scanner)]
        {
            let files = scanner::RvList::new(
                headers.iter_mut()
                    .map(|(_, _, words, _)| scanner::RvList::new(std::mem::take(words)))
                    .collect(),
            );
            let edits = scanner::rv_package_exports(
                files,
                |file, key, name| {
                    let owner = self.owner(headers[file as usize].0);
                    scope.resolve(self, owner, key.as_deref(), &name)
                },
                |name| used.contains(&name),
            )?;
            for edit in edits.into_vec() {
                let file = edit.p_file as usize;
                let starts = &headers[file].3;
                let from = starts[edit.p_first as usize];
                let to = starts[edit.p_last as usize] + edit.p_width as usize;
                sources[file].1.replace_range(from..to, &edit.p_value);
            }
        }
        #[cfg(not(rv_scanner))]
        {
            let mut mapped = BTreeMap::new();
            let mut serial = 0;
            let mut portable = |ns: String| {
                if !ns.contains('.') {
                    return ns;
                }
                mapped
                    .entry(ns)
                    .or_insert_with(|| loop {
                        serial += 1;
                        let name = format!("rv_package_{serial}");
                        if !used.contains(&name) {
                            break name;
                        }
                    })
                    .clone()
            };
            for ((_, text), (path, module, words, starts)) in sources.iter_mut().zip(headers) {
                let owner = self.owner(path);
                let mut edits = vec![];
                if !module.is_empty() {
                    if words.len() < 3 {
                        return Err("incomplete local module header".into());
                    }
                    let label = portable(scope.namespace(owner, &module));
                    edits.push((starts[1]..starts[1] + module.len(), label));
                }
                for (i, pair) in words.windows(2).enumerate() {
                    if pair[0] != "use" || pair[1] != "local" {
                        continue;
                    }
                    let qualified = words.get(i + 3).is_some_and(|word| word == ".");
                    let key = qualified.then(|| words[i + 2].as_str());
                    let pos = i + if qualified { 4 } else { 2 };
                    if pos + 1 >= words.len() {
                        return Err("incomplete local module header".into());
                    }
                    let name = &words[pos];
                    let mut replacement = portable(scope.resolve(self, owner, key, name)?);
                    if &replacement != name && words[pos + 1] != "as" {
                        replacement.push_str(&format!(" as {name}"));
                    }
                    edits.push((starts[i + 2]..starts[pos] + name.len(), replacement));
                }
                for (span, value) in edits.into_iter().rev() {
                    text.replace_range(span, &value);
                }
            }
        }
        Ok(())
    }
}
