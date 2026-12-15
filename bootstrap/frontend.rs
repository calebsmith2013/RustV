// SPDX-License-Identifier: GPL-3.0-only
//! Source-only check for an application, a library or an editor snapshot.
//! No scratch directory, native metadata, Cargo invocation or host compiler.
use super::{compile_sources, Libraries, Result};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub(super) fn check(
    args: &[OsString],
    library: bool,
    buffers: Option<&BTreeMap<PathBuf, String>>,
) -> Result<()> {
    let mut paths: Vec<_> = args.iter().map(Path::new).collect();
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()).then_with(|| a.cmp(b)));
    if paths.is_empty() {
        return Err("check --fast needs a RustV project or source file".into());
    }
    let files = paths
        .into_iter()
        .map(|file| {
            if file.extension().is_none_or(|ext| ext != "rv") {
                return Err(format!(
                    "{}: check --fast requires RustV sources. Use rustv check for native inputs",
                    file.display()
                ));
            }
            let source = match buffers {
                Some(files) => files
                    .get(file)
                    .cloned()
                    .ok_or_else(|| format!("missing editor buffer for {}", file.display()))?,
                None => super::read_source(file, false)?,
            };
            Ok((file, source))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut libraries = Libraries {
        frontend_only: true,
        complete_types: true,
        sdk_only: true,
        ..Libraries::default()
    };
    compile_sources(&files, &mut libraries)?;
    if !library && !libraries.has_main {
        return Err("expected fn main(). Use rustv check --fast --lib to check functions without an entry point.".into());
    }
    Ok(())
}
