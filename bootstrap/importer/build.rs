// SPDX-License-Identifier: GPL-3.0-only
// A clean build has no importer executable. Use the two bootstrap syntax
// modules to translate the real importer, including their own replacements.
use std::{env, fs, io};
use std::path::Path;

#[allow(dead_code)]
mod project_headers;
#[allow(dead_code)]
mod project_syntax;

// Write only changed modules into Cargo's private directory. Files in
// another target or a concurrently running build keep their own copies.
fn lower(source: &Path, output: &Path) -> io::Result<()> {
    let code = fs::read_to_string(source)?;
    let translated = project_syntax::lower(&code).map_err(|problem| {
        io::Error::new(io::ErrorKind::InvalidData, format!("{}:{problem}", source.display()))
    })?;
    if fs::read(output).ok().as_deref() != Some(translated.as_bytes()) {
        fs::write(output, translated)?;
    }
    Ok(())
}

// Keep this list explicit. A stray source file beside the importer
// must never supply a missing module in an incremental build.
fn main() -> io::Result<()> {
    // A shared Cargo target can already contain newer translations from
    // another SDK. Recheck the sources when its generated core changes.
    println!("cargo:rerun-if-env-changed=RUSTV_CORE_DIR");
    let directory = env::var_os("OUT_DIR").expect("Cargo output directory");
    let root = Path::new(&directory);
    for name in [
        "archive", "bytes", "constants", "control", "imports", "iteration", "main",
        "manifest", "maps", "numeric", "pack_toml", "paths", "project", "project_cache",
        "project_diagnostics", "project_headers", "project_syntax", "project_workers",
        "project_workspace", "ranges", "records", "strings", "types", "vectors",
    ] {
        let source = Path::new("src").join(format!("{name}.rv"));
        println!("cargo:rerun-if-changed={}", source.display());
        lower(&source, &root.join(format!("{name}.rs")))?;
    }
    Ok(())
}
