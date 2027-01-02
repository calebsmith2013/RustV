// SPDX-License-Identifier: GPL-3.0-only
//! A complete, read-only input set for CLI tools sharing the editor's index.
//! A dependency may supply declarations but must never be edited as a side
//! effect of working on its caller.
use super::super::package_scope::Packages;
use super::{
    index::{Document, Index},
    sdk, workspace, Result,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::PathBuf;

pub(super) struct Project {
    pub index: Index,
    pub original: BTreeMap<PathBuf, String>,
    assets: super::super::assets::Assets,
}

impl Project {
    pub fn load(args: &[OsString], tests: bool) -> Result<Self> {
        let selected = workspace::resolve(args)?;
        let (files, count, ownership) = if let Some(project) = selected.as_ref() {
            let extra = if tests { project.tests()? } else { vec![] };
            let mut files = project.files.clone();
            let count = project.owned + extra.len();
            files.splice(project.owned..project.owned, extra);
            (files, count, project.packages.clone())
        } else {
            (
                args.iter().map(PathBuf::from).collect(),
                args.len(),
                Packages::default(),
            )
        };
        Self::from_files(files, count, ownership, selected.as_ref())
    }

    pub fn from_files(files: Vec<PathBuf>, count: usize, ownership: Packages,
        project: Option<&workspace::Project>) -> Result<Self> {
        if files.is_empty() {
            return Err("expected a RustV source or project".into());
        }
        let mut paths = Vec::new();
        let mut owned = BTreeSet::new();
        let mut original = BTreeMap::new();
        let mut documents = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut assets = super::super::assets::Assets::default();
        for (i, file) in files.into_iter().enumerate() {
            if file.extension().is_none_or(|ext| ext != "rv") {
                return Err(format!("expected a RustV source, got {}", file.display()));
            }
            let error = |e| format!("{}: {e}", file.display());
            let path = std::path::absolute(&file).map_err(error)?;
            if !seen.insert(path.canonicalize().map_err(error)?) {
                return Err(format!("duplicate source {}", path.display()));
            }
            let selected = project.filter(|project| project.files.contains(&file));
            let text = assets.read_source_as(&path, &file, selected)
                .map_err(|message| format!("{}: {message}", file.display()))?;
            let doc = Document::new(sdk::file_url(&path)?, text.clone());
            if i < count {
                owned.insert(path.clone());
            }
            original.insert(path.clone(), text);
            documents.insert(path.clone(), doc);
            paths.push(path);
        }
        let mut index = Index {
            files: documents,
            owned,
            paths,
            ownership,
        };
        index.qualify();
        Ok(Self { index, original, assets })
    }

    pub fn analyze(&self) -> Result<()> {
        self.analyze_results(false).map(drop)
    }

    pub fn analyze_results(&self, lint: bool) -> Result<BTreeMap<PathBuf, Vec<usize>>> {
        let sources = self
            .index
            .paths
            .iter()
            .map(|p| (p.as_path(), self.index.files[p].text.as_str()))
            .collect::<Vec<_>>();
        let mut libraries = super::super::Libraries {
            complete_types: true,
            ownership: self.index.ownership.clone(),
            discarded_results: lint.then(BTreeMap::new),
            origins: Some(super::super::diagnostics::Sources::default()),
            assets: self.assets.clone_sources()?,
            ..Default::default()
        };
        super::super::compile_sources(&sources, &mut libraries)?;
        Ok(libraries.discarded_results.unwrap_or_default())
    }
}
