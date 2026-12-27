// SPDX-License-Identifier: GPL-3.0-only
//! Select an explicit project and launch an embedded RustV program.
//! Project code and environment files are never compiler inputs.
use super::{launch, lsp, watch, workspace, Result};
use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, IsTerminal},
    path::PathBuf,
    process::Command,
};

const EDITOR: &[(&str, &str)] = &[
    ("files.rv", include_str!("../tools/project/files.rv")),
    ("env.rv", include_str!("../tools/project/env.rv")),
    ("keys.rv", include_str!("../tools/project/keys.rv")),
    ("screen.rv", include_str!("../tools/project/screen.rv")),
];
const SERVER: &[(&str, &str)] = &[
    ("files.rv", include_str!("../tools/project/files.rv")),
    ("mcp.rv", include_str!("../tools/project/mcp.rv")),
    ("rpc.rv", include_str!("../tools/project/rpc.rv")),
];
const ENV: &str = "rustv env [--project DIRECTORY] [--list | --check | --example | --set NAME | --unset NAME | --line]";
const MCP: &str = "rustv mcp [--stdio] [--project DIRECTORY | --no-project]";

// No request can change the process directory. An explicitly supplied path
// has to name the root itself, never an arbitrary child of another project.
fn project(server: bool, args: &mut Vec<OsString>) -> Result<Option<PathBuf>> {
    if server && watch::take(args, "--no-project") {
        return Ok(None);
    }
    if let Some(i) = args.iter().position(|a| a == "--project") {
        args.remove(i);
        if i >= args.len() {
            return Err("expected a project directory after --project".into());
        }
        let dir = PathBuf::from(args.remove(i))
            .canonicalize()
            .map_err(|_| "cannot open the selected project")?;
        if !dir.is_dir() || workspace::root(&dir) != Some(&dir) {
            return Err("select a RustV project root".into());
        }
        return Ok(Some(dir));
    }
    match workspace::current() {
        Ok(dir) => Ok(Some(dir)),
        Err(_) if server => Ok(None),
        Err(e) => Err(e),
    }
}

pub(super) fn run(server: bool, options: &[OsString]) -> Result<()> {
    let usage = if server { MCP } else { ENV };
    if options.iter().any(|a| a == "--help" || a == "-h") {
        let tip = if server {
            "Serve read-only SDK help and project setting names over standard input and output."
        } else {
            "Edit .env with hidden values. ^N adds, ^O saves and ^X exits. --set reads one line from stdin."
        };
        println!("{usage}\n{tip}");
        return Ok(());
    }
    let mut args = options.to_vec();
    let root = project(server, &mut args)?;
    if server {
        watch::take(&mut args, "--stdio");
        if !args.is_empty() {
            return Err(usage.into());
        }
    } else {
        match args.as_slice() {
            [] if io::stdin().is_terminal() && io::stdout().is_terminal() => (),
            [mode]
                if ["--list", "--check", "--example", "--line"]
                    .iter()
                    .any(|v| mode == v) =>
            {
                ()
            }
            [flag, _] if flag == "--set" || flag == "--unset" => (),
            _ => return Err(usage.into()),
        }
    }
    let work = launch::Work::new(&env::temp_dir())?;
    let program = work.0.join(format!("tool{}", env::consts::EXE_SUFFIX));
    let sources = if server { SERVER } else { EDITOR };
    launch::build_tool(&work, &program, sources.iter().copied())?;
    let mut command = Command::new(program);
    if let Some(dir) = &root {
        command.current_dir(dir);
    }
    if server {
        let catalog = work.0.join("standard.json");
        fs::write(&catalog, lsp::console_signatures()).map_err(|e| e.to_string())?;
        command
            .arg(catalog)
            .arg(include_str!("../VERSION").trim())
            .arg(if root.is_some() {
                "project"
            } else {
                "language"
            });
    } else if args.is_empty() {
        command.arg("--screen");
    } else {
        command.args(args);
    }
    let status = command
        .status()
        .map_err(|e| format!("cannot start project tool: {e}"))?;
    if !status.success() {
        return Err(format!("project tool exited with {status}"));
    }
    Ok(())
}
