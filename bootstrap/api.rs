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
    let directory = path.is_dir();
    let json = path.extension().is_some_and(|s| s == "json");
    #[cfg(rv_scanner)]
    let with_lock = {
        use super::scanner::{rv_reference_input, rv_ReferenceInput::*};
        match rv_reference_input(directory, json, locked) {
            v_Snapshot => return Ok(path),
            v_Locked => true,
            v_Source => false,
        }
    };
    #[cfg(not(rv_scanner))]
    let with_lock = {
        if !directory && json { return Ok(path); }
        locked && directory
    };
    let mut args = vec![input.clone()];
    if with_lock {
        args.push("--locked".into());
    }
    let file = work.0.join(name);
    let snapshot = lsp::snapshot(&args)?;
    fs::write(&file, snapshot)
        .map_err(|e| format!("cannot stage API for {}: {e}", path.display()))?;
    Ok(file)
}

#[cfg(rv_scanner)]
fn operands(args: &[OsString]) -> Result<Option<(OsString, OsString, bool, bool)>> {
    use super::scanner;
    let words = args.iter().map(|s| s.to_string_lossy().into_owned()).collect();
    Ok(scanner::rv_reference_api(scanner::RvList::new(words)).map_err(|_| USAGE)?
        .map(|(old, new, json, locked)| (args[old as usize].clone(), args[new as usize].clone(), json, locked)))
}

#[cfg(not(rv_scanner))]
fn operands(args: &[OsString]) -> Result<Option<(OsString, OsString, bool, bool)>> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(None);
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
    Ok(Some((old.clone(), new.clone(), json, locked)))
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let Some((old, new, json, locked)) = operands(args)? else {
        println!("{USAGE}");
        return Ok(());
    };
    let work = Work::new(&env::temp_dir())?;
    let left = materialize(&old, &work, "old.json", locked)?;
    let right = materialize(&new, &work, "new.json", locked)?;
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
