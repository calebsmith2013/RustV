// SPDX-License-Identifier: GPL-3.0-only
//! Filesystem access for the RustV library codec. The caller supplies a
//! private staging area. No output file is opened until validation succeeds.
use super::{error, Result};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

#[path = "values/zip_members.rs"]
mod host;
include!(concat!(env!("RUSTV_CORE_DIR"), "/library_archive.rs"));

fn bounded(file: File, limit: u64) -> Result<Arc<[u8]>> {
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(error)?;
    Ok(bytes.into())
}

pub(super) fn pack(root: &Path, names: Vec<String>, output: &Path) -> Result<String> {
    let (archive, digest) = rustv::rv_library_pack_files(rustv::RvList::new(names), |name, limit| {
        bounded(File::open(root.join(name)).map_err(error)?, limit)
    })?;
    File::create_new(output)
        .and_then(|mut file| file.write_all(&archive))
        .map_err(error)?;
    Ok(digest)
}

pub(super) fn unpack(input: &Path, root: &Path, expected: Option<&str>) -> Result<String> {
    let file = File::open(input).map_err(error)?;
    if !file.metadata().map_err(error)?.is_file() {
        return Err("expected a library ZIP file".into());
    }
    let (_, _, limit) = rustv::rv_library_limits();
    let (digest, files) = rustv::rv_library_open(
        bounded(file, limit)?,
        expected.map(str::to_owned),
        super::super::scanner::archived_manifest,
    )?;
    fs::create_dir(root).map_err(error)?;
    for (name, data) in files.into_vec() {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).map_err(error)?;
        File::create_new(path)
            .and_then(|mut f| f.write_all(&data))
            .map_err(error)?;
    }
    Ok(digest)
}
