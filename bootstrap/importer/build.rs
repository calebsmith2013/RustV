// SPDX-License-Identifier: GPL-3.0-only
// A clean build has no importer executable. Stage zero translates the same
// RustV adapter builder used for the SDK. Cargo runs it on the build host.
use std::{env, fs, io};
use std::path::Path;

#[allow(dead_code, unused_imports, unused_variables, unused_parens, nonstandard_style)]
mod builder {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/native_builder.rs"));
}

// Write only changed modules into Cargo's private directory. Files in
// another target or a concurrently running build keep their own copies.
fn lower(source: &Path, output: &Path) -> io::Result<()> {
    let code = fs::read_to_string(source)?;
    let translated = builder::rv_translate(code).map_err(|problem| {
        io::Error::new(io::ErrorKind::InvalidData, format!("{}: {problem}", source.display()))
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
