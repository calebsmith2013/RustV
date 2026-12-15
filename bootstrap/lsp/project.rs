// SPDX-License-Identifier: GPL-3.0-only
//! A complete, read-only input set for CLI tools sharing the editor's index.
//! A dependency may supply declarations but must never be edited as a side
//! effect of working on its caller.
use super::{
    index::{Document, Index},
    sdk, workspace, Result,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

pub(super) struct Project {
    pub index: Index,
    pub original: BTreeMap<PathBuf, String>,
}

impl Project {
    pub fn load(args: &[OsString], tests: bool) -> Result<Self> {
        let (files, count) = if let Some(project) = workspace::resolve(args)? {
            let extra = if tests { project.tests()? } else { vec![] };
            let mut files = project.files;
            let count = project.owned + extra.len();
            files.splice(project.owned..project.owned, extra);
            (files, count)
        } else {
            (args.iter().map(PathBuf::from).collect(), args.len())
        };
        Self::from_files(files, count)
    }

    pub fn from_files(files: Vec<PathBuf>, count: usize) -> Result<Self> {
        if files.is_empty() {
            return Err("expected a RustV source or project".into());
        }
        let mut paths = Vec::new();
        let mut owned = BTreeSet::new();
        let mut original = BTreeMap::new();
        let mut documents = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (i, file) in files.into_iter().enumerate() {
            if file.extension().is_none_or(|ext| ext != "rv") {
                return Err(format!("expected a RustV source, got {}", file.display()));
            }
            let error = |e| format!("{}: {e}", file.display());
            let path = std::path::absolute(&file).map_err(error)?;
            if !seen.insert(path.canonicalize().map_err(error)?) {
                return Err(format!("duplicate source {}", path.display()));
            }
            let text = fs::read_to_string(&path).map_err(error)?;
            let doc = Document::new(sdk::file_url(&path)?, text.clone());
            if i < count {
                owned.insert(path.clone());
            }
            original.insert(path.clone(), text);
            documents.insert(path.clone(), doc);
            paths.push(path);
        }
        Ok(Self {
            index: Index {
                files: documents,
                owned,
                paths,
            },
            original,
        })
    }

    pub fn analyze(&self) -> Result<()> {
        let sources = self
            .index
            .paths
            .iter()
            .map(|p| (p.as_path(), self.index.files[p].text.as_str()))
            .collect::<Vec<_>>();
        let mut libraries = super::super::Libraries {
            complete_types: true,
            origins: Some(super::super::diagnostics::Sources::default()),
            ..Default::default()
        };
        super::super::compile_sources(&sources, &mut libraries).map(|_| ())
    }
}
