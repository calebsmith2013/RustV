// SPDX-License-Identifier: GPL-3.0-only
//! Stage the driver, project and catalog for a RustV console session.
use super::{
    driver_path,
    json::quote,
    launch::{self, Work},
    lockfile, lsp, workspace, Result,
};
use std::{env, ffi::OsString, fs, path::Path, process::Command};

pub(super) const USAGE: &str = "rustv console [--locked] [LIBRARY]";
const SOURCES: &[(&str, &str)] = &[
    ("console.rv", include_str!("../tools/console.rv")),
    ("names.rv", include_str!("../compiler/names.rv")),
    ("fields.rv", include_str!("../compiler/fields.rv")),
];

fn write(path: &Path, contents: &str) -> Result<()> {
    fs::write(path, contents).map_err(|e| format!("cannot prepare console {}: {e}", path.display()))
}

#[cfg(not(rv_scanner))]
fn selection(options: &[OsString]) -> Result<Option<bool>> {
    if options.iter().any(|a| a == "--help" || a == "-h") { return Ok(None); }
    let mut args = options.to_vec();
    let locked = super::watch::take(&mut args, "--locked");
    if args.len() > 1 || args.iter().any(|s| s.as_encoded_bytes().starts_with(b"-")) {
        return Err(USAGE.into());
    }
    match args.as_slice() {
        [] if !locked => Ok(Some(false)),
        [_] => Ok(Some(true)),
        _ => Err(USAGE.into()),
    }
}

#[cfg(rv_scanner)]
fn selection(options: &[OsString]) -> Result<Option<bool>> {
    use super::scanner::{rv_console_arguments, RvList};
    let words = options.iter().map(|s| s.to_string_lossy().into_owned()).collect();
    rv_console_arguments(RvList::new(words), USAGE.into())
}

pub(super) fn run(options: &[OsString]) -> Result<()> {
    let Some(import) = selection(options)? else {
        println!(
            "{USAGE}\nOpen a native session. Use :help for commands and :run to execute code."
        );
        return Ok(());
    };
    let library = if import {
        Some(workspace::resolve(options)?.ok_or("expected a local library project")?)
    } else { None };
    let mut tests = env::current_dir().map_err(|e| e.to_string())?;
    let mut work = Work::new(&env::temp_dir())?;
    if let Some(lib) = &library {
        tests = lib.entry.canonicalize().map_err(|e| e.to_string())?;
        tests.pop();
        // Local dependencies use relative paths, including on Windows.
        if lockfile::relative(&work.0.canonicalize().map_err(|e| e.to_string())?, &tests).is_err() {
            work = Work::new(&tests)?;
        }
    }
    let client = work.0.join("client");
    fs::create_dir(&client).map_err(|e| e.to_string())?;
    let relative = if let Some(project) = library {
        let root = project.root.canonicalize().map_err(|e| e.to_string())?;
        Some(lockfile::relative(&client.canonicalize().map_err(|e| e.to_string())?, &root)?)
    } else { None };
    #[cfg(rv_scanner)]
    super::scanner::rv_console_client(
        relative, lockfile::NAME.into(), |path| quote(&path), || lsp::snapshot(options),
        || lockfile::contents(&workspace::Project::load(&client)?),
        lsp::console_signatures,
        |local, name, data| {
            let dir = if local { &client } else { &work.0 };
            write(&dir.join(name), &data)
        },
    )?;
    #[cfg(not(rv_scanner))]
    {
        let mut manifest = String::from("[package]\nname = \"console-client\"\n");
        let mut api = r#"{"project":"","modules":{},"items":[]}"#.to_owned();
        if let Some(relative) = relative {
            manifest.push_str(&format!("[dependencies]\nsubject = {}\n", quote(&relative)));
            api = lsp::snapshot(options)?;
        }
        write(&client.join("RustV.toml"), &manifest)?;
        write(&client.join("main.rv"), "fn main() {}\n")?;
        // Lock the library itself as well as its dependencies. A live session
        // must not silently load a changed definition for an earlier value.
        let project = workspace::Project::load(&client)?;
        write(&client.join(lockfile::NAME), &lockfile::contents(&project)?)?;
        write(&work.0.join("library.json"), &api)?;
        write(&work.0.join("standard.json"), &lsp::console_signatures())?;
    }

    let program = work.0.join(format!("session{}", env::consts::EXE_SUFFIX));
    let evaluator = work.0.join(format!("evaluate{}", env::consts::EXE_SUFFIX));
    launch::build_scanner_tool(&work, &program, SOURCES)?;
    let status = Command::new(program)
        .arg(driver_path()?)
        .arg(&work.0)
        .arg(evaluator)
        .arg(tests)
        .status()
        .map_err(|e| format!("cannot start console: {e}"))?;
    if !status.success() {
        return Err(format!("console exited with {status}"));
    }
    Ok(())
}
