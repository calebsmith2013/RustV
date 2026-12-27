// SPDX-License-Identifier: GPL-3.0-only
//! Native handles for the RustV temporary entry policy.
// Share one native entropy provider with the standard modules.
#[path = "../modules/random/entropy.rs"]
pub mod entropy;
#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
mod unix;
#[path = "../file_identity.rs"]
mod file_identity;

mod anonymous;
pub use anonymous::anonymous;
mod named;
pub use named::{publish_new, NamedFile};

use file_identity::rustv as id;
use std::{
    fs::{DirBuilder, File},
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

fn random() -> Result<id::rv_Suffix, String> {
    let mut bytes = [0; 16];
    entropy::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(id::rv_Suffix(
        u64::from_le_bytes(bytes[..8].try_into().unwrap()),
        u64::from_le_bytes(bytes[8..].try_into().unwrap()),
    ))
}

/// The original open handle lives until the guard is consumed or dropped.
pub struct Entry(Option<id::rv_Temporary>);

impl Entry {
    fn create(
        parent: &Path,
        prefix: &str,
        suffix: &str,
        directory: bool,
        mut exclusive: impl FnMut(&Path) -> io::Result<Option<File>>,
    ) -> io::Result<Self> {
        let mut cause = None;
        let result = id::rv_temporary(
            std::path::absolute(parent)?,
            prefix.to_owned(),
            suffix.to_owned(),
            directory,
            random,
            |name| match exclusive(&name) {
                Ok(Some(file)) => Ok(Some(Arc::new(file))),
                Ok(None) => id::rv_open_entry(name).map(Some),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(None),
                Err(e) => {
                    let message = e.to_string();
                    cause = Some(e);
                    Err(message)
                }
            },
        );
        result
            .map(|entry| Self(Some(entry)))
            .map_err(|message| cause.unwrap_or_else(|| io::Error::other(message)))
    }

    pub fn scratch() -> io::Result<Self> {
        Self::directory(&std::env::temp_dir(), ".tmp")
    }

    pub fn directory(parent: &Path, prefix: &str) -> io::Result<Self> {
        Self::directory_with_suffix(parent, prefix, "")
    }

    pub fn directory_with_suffix(parent: &Path, prefix: &str, suffix: &str) -> io::Result<Self> {
        let builder = &mut DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        Self::create(parent, prefix, suffix, true, |name| {
            builder.create(name).map(|()| None)
        })
    }

    pub fn file(parent: &Path) -> io::Result<Self> {
        NamedFile::new_in(parent).map(NamedFile::into_entry)
    }

    fn entry(&self) -> &id::rv_Temporary {
        self.0.as_ref().unwrap()
    }

    pub fn path(&self) -> &Path {
        &self.entry().p_name
    }

    pub fn matches(&self, name: &Path) -> io::Result<bool> {
        let entry = self.entry();
        id::rv_matches(entry.p_original.clone(), name.to_owned()).map_err(io::Error::other)
    }

    pub fn verify(&self) -> io::Result<()> {
        id::rv_verify(self.entry().clone()).map_err(io::Error::other)
    }

    pub fn keep(mut self) -> PathBuf {
        self.0.take().unwrap().p_name
    }

    pub fn close(mut self) -> io::Result<()> {
        id::rv_discard(self.0.take().unwrap()).map_err(io::Error::other)
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        if let Some(entry) = self.0.take() {
            let _ = id::rv_discard(entry);
        }
    }
}

#[cfg(test)]
mod tests;
