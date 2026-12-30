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

// A Linux Studio kit can stage the same RustV program once. Look only
// beside this compiler. The receipt catches mixed source versions and
// incomplete copies. The kit installer verifies its own full inventory.
fn staged_server() -> Option<PathBuf> {
    #[cfg(all(target_os = "linux", any(rv_prebuilt, portable_sdk, bundled_driver)))]
    {
        use std::os::unix::fs::PermissionsExt;
        let driver = super::driver_path().ok()?;
        let program = driver.with_file_name("rustv-mcp");
        let stamp = driver.with_file_name("rustv-mcp.sha256");
        let metadata = fs::symlink_metadata(&stamp).ok()?;
        if !metadata.is_file() || metadata.len() > 160 { return None; }
        let expected = fs::read_to_string(stamp).ok()?;
        let file = fs::symlink_metadata(&program).ok()?;
        if !file.is_file() || file.len() > 64 * 1024 * 1024 || file.permissions().mode() & 0o111 == 0 {
            return None;
        }
        // The installer checks the executable digest. At launch compare
        // only the embedded sources and size, without hashing a multi-MiB
        // program on every short-lived SDK session.
        let mut fields = expected.lines();
        let source = fields.next()?;
        let binary = fields.next()?;
        if fields.next()?.parse::<u64>().ok()? != file.len() || fields.next().is_some()
            || binary.len() != 64 || !binary.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut digest = super::sdk_digest::Sha256::new();
        digest.update(include_bytes!("../VERSION"));
        for (_, source) in SERVER { digest.update(source); }
        if source != digest.finish() { return None; }
        Some(program)
    }
    #[cfg(not(all(target_os = "linux", any(rv_prebuilt, portable_sdk, bundled_driver))))]
    None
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
    // Only the executable is reusable. Construct a fresh catalog and
    // project scope for every process, including --no-project sessions.
    if server {
        let catalog = work.0.join("standard.json");
        fs::write(&catalog, lsp::mcp_catalog()?).map_err(|e| e.to_string())?;
        args = vec![
            catalog.into_os_string(),
            include_str!("../VERSION").trim().into(),
            if root.is_some() { "project".into() } else { "language".into() },
        ];
    } else if args.is_empty() {
        args.push("--screen".into());
    }
    let run = |program| {
        let mut command = Command::new(program);
        if let Some(dir) = &root { command.current_dir(dir); }
        command.args(&args).status()
    };
    let staged = if server { staged_server() } else { None };
    // Retry only a failed launch. Never replay a session after it read
    // from stdin or wrote a response.
    let status = if let Some(status) = staged.and_then(|tool| run(tool).ok()) {
        status
    } else {
        let program = work.0.join(format!("tool{}", env::consts::EXE_SUFFIX));
        let sources = if server { SERVER } else { EDITOR };
        launch::build_tool(&work, &program, sources.iter().copied())?;
        run(program).map_err(|e| format!("cannot start project tool: {e}"))?
    };
    if !status.success() {
        return Err(format!("project tool exited with {status}"));
    }
    Ok(())
}
