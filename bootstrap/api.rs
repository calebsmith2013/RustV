// SPDX-License-Identifier: GPL-3.0-only
//! Select the two public APIs without executing either project's code.
//! The comparator is a RustV program. It uses the compiler's own source
//! scanner and generic bound rules, including in the standalone Rust seed.
use super::{
    launch::{self, Work},
    lsp, Result,
};
use std::{env, ffi::OsString, fs, path::PathBuf, process::Command};

const USAGE: &str = "usage: rustv api diff [--json] [--locked] OLD NEW\n\
    Compare two project directories, RustV sources or rustv doc --json files.\n\
    Exit 0 for compatible, 1 for breaking and 2 for unknown.";
const SOURCES: &[(&str, &str)] = &[
    ("api_diff.rv", include_str!("../tools/api_diff.rv")),
    ("bound_proof.rv", include_str!("../compiler/bound_proof.rv")),
];

fn materialize(input: &OsString, work: &Work, name: &str, locked: bool) -> Result<PathBuf> {
    let path = PathBuf::from(input);
    if !path.is_dir() && path.extension().is_some_and(|s| s == "json") {
        return Ok(path);
    }
    let mut args = vec![input.clone()];
    if locked && path.is_dir() {
        args.push("--locked".into());
    }
    let file = work.0.join(name);
    let snapshot = lsp::snapshot(&args)?;
    fs::write(&file, snapshot)
        .map_err(|e| format!("cannot stage API for {}: {e}", path.display()))?;
    Ok(file)
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let mut paths = args.to_vec();
    let json = super::watch::take(&mut paths, "--json");
    let locked = super::watch::take(&mut paths, "--locked");
    let [command, old, new] = paths.as_slice() else {
        return Err(USAGE.into());
    };
    if command != "diff"
        || [old, new]
            .iter()
            .any(|s| s.to_string_lossy().starts_with('-'))
    {
        return Err(USAGE.into());
    }
    let work = Work::new(&env::temp_dir())?;
    let left = materialize(old, &work, "old.json", locked)?;
    let right = materialize(new, &work, "new.json", locked)?;
    let exe = work.0.join(format!("api_diff{}", env::consts::EXE_SUFFIX));
    launch::build_scanner_tool(&work, &exe, SOURCES)?;
    let status = Command::new(exe)
        .arg(left)
        .arg(right)
        .arg(if json { "json" } else { "text" })
        .status()
        .map_err(|e| format!("cannot start API checker: {e}"))?;
    drop(work);
    if !status.success() {
        std::process::exit(status.code().unwrap_or(2));
    }
    Ok(())
}
