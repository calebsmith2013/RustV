// SPDX-License-Identifier: GPL-3.0-only
//! A native module lowers from its source bytes alone. Keep a fingerprint
//! of each successful input/output pair next to the previous snapshot.
//! Ordinary modules still run emit-sync, which uses a separate compiler.
use super::syntax;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Write},
    path::Path,
    sync::Mutex,
};

// Project names cannot start with a dot. The table stays outside all Cargo
// packages, with no filenames, timestamps or paths supplied by the cache.
const FILE: &str = ".rustv-native-v1";
type Hash = [u8; 32];

fn pair(source: &str, generated: &str) -> Hash {
    Sha256::new()
        .chain_update((source.len() as u64).to_le_bytes())
        .chain_update(source)
        .chain_update(generated)
        .finalize()
        .into()
}

fn previous(root: &Path, compiler: Hash) -> Option<BTreeSet<Hash>> {
    let path = root.join(FILE);
    let meta = path.symlink_metadata().ok()?;
    // Ignore a damaged or oversized cache. Even a million modules fit.
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return None;
    }
    let data = fs::read(path).ok()?;
    let records = data.strip_prefix(compiler.as_slice())?;
    if records.len() % 32 != 0 {
        return None;
    }
    Some(
        records
            .chunks_exact(32)
            .map(|h| h.try_into().unwrap())
            .collect(),
    )
}

#[derive(Default)]
struct Snapshot {
    entries: BTreeSet<Hash>,
    reused: usize,
}

pub(super) struct Index {
    compiler: Hash,
    valid: BTreeSet<Hash>,
    fresh: Mutex<Snapshot>,
}

impl Index {
    pub fn open(root: &Path) -> Option<Self> {
        // Do not depend on version strings or installation paths. Two
        // development builds can have the same version but different syntax.
        let binary = fs::read(env::current_exe().ok()?).ok()?;
        let compiler = Sha256::digest(binary).into();
        Some(Self {
            compiler,
            valid: previous(root, compiler).unwrap_or_default(),
            fresh: Mutex::default(),
        })
    }

    pub fn lower(&self, source: &str, old: Option<&Path>) -> Result<String, String> {
        // The workspace has already checked the entire old tree for links.
        if let Some(path) = old.filter(|_| !self.valid.is_empty()) {
            if let Ok(text) = fs::read_to_string(path) {
                let key = pair(source, &text);
                if self.valid.contains(&key) {
                    let mut fresh = self.fresh.lock().unwrap();
                    fresh.entries.insert(key);
                    fresh.reused += 1;
                    return Ok(text);
                }
            }
        }
        let text = syntax::lower(source)?;
        let key = pair(source, &text);
        self.fresh.lock().unwrap().entries.insert(key);
        Ok(text)
    }

    pub fn save(self, root: &Path) -> io::Result<usize> {
        let fresh = self.fresh.into_inner().unwrap();
        if !fresh.entries.is_empty() {
            let mut file = io::BufWriter::new(fs::File::create_new(root.join(FILE))?);
            file.write_all(&self.compiler)?;
            for key in fresh.entries {
                file.write_all(&key)?;
            }
            file.flush()?;
        }
        Ok(fresh.reused)
    }
}
