// SPDX-License-Identifier: GPL-3.0-only
//! Select an explicit project and launch an embedded RustV program.
//! Project code and environment files are never compiler inputs.
use super::{launch, lsp, workspace, Result};
#[cfg(not(rv_scanner))]
use super::watch;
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
pub(super) fn resolve(server: bool, selected: Option<&OsString>) -> Result<Option<PathBuf>> {
    if let Some(path) = selected {
        let dir = PathBuf::from(path)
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

type Invocation = (Option<PathBuf>, Vec<OsString>);

#[cfg(rv_scanner)]
fn arguments(server: bool, options: &[OsString], usage: &str) -> Result<Option<Invocation>> {
    use super::scanner::{rv_project_tool, RvList};
    let words = options.iter().map(|arg| arg.to_string_lossy().into_owned()).collect();
    let mut root = None;
    let args = rv_project_tool(server, RvList::new(words), usage.to_owned(), |index| {
        root = resolve(server, index.map(|i| &options[i as usize]))?;
        Ok(())
    }, || io::stdin().is_terminal() && io::stdout().is_terminal())?;
    Ok(args.map(|slots| {
        let words = slots.into_vec().into_iter().map(|i| options[i as usize].clone()).collect();
        (root, words)
    }))
}

#[cfg(not(rv_scanner))]
fn arguments(server: bool, options: &[OsString], usage: &str) -> Result<Option<Invocation>> {
    if options.iter().any(|a| a == "--help" || a == "-h") { return Ok(None); }
    let mut args = options.to_vec();
    let root = if server && watch::take(&mut args, "--no-project") {
        None
    } else if let Some(i) = args.iter().position(|a| a == "--project") {
        args.remove(i);
        if i >= args.len() {
            return Err("expected a project directory after --project".into());
        }
        resolve(server, Some(&args.remove(i)))?
    } else {
        resolve(server, None)?
    };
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
    Ok(Some((root, args)))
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
        let fingerprint = || {
            let mut digest = super::sdk_digest::Sha256::new();
            digest.update(include_bytes!("../VERSION"));
            for (_, source) in SERVER { digest.update(source); }
            digest.finish()
        };
        #[cfg(rv_scanner)]
        if !super::scanner::rv_project_worker(expected, file.len(), fingerprint) { return None; }
        #[cfg(not(rv_scanner))]
        {
            let mut fields = expected.lines();
            let source = fields.next()?;
            let binary = fields.next()?;
            if fields.next()?.parse::<u64>().ok()? != file.len() || fields.next().is_some()
                || binary.len() != 64 || !binary.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            if source != fingerprint() { return None; }
        }
        Some(program)
    }
    #[cfg(not(all(target_os = "linux", any(rv_prebuilt, portable_sdk, bundled_driver))))]
    None
}

pub(super) fn run(server: bool, options: &[OsString]) -> Result<()> {
    let usage = if server { MCP } else { ENV };
    let Some((root, mut args)) = arguments(server, options, usage)? else {
        use std::io::Write;
        let tip = if server {
            "Serve read-only SDK help and project setting names over standard input and output."
        } else {
            "Edit .env with hidden values. ^N adds, ^O saves and ^X exits. --set reads one line from stdin."
        };
        return writeln!(io::stdout().lock(), "{usage}\n{tip}").map_err(|e| e.to_string());
    };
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
    let outcome = |status: std::process::ExitStatus| {
        if status.success() { Ok(()) } else { Err(format!("project tool exited with {status}")) }
    };
    let staged = || staged_server().and_then(|program| run(program).ok()).map(outcome);
    let fresh = || {
        let program = work.0.join(format!("tool{}", env::consts::EXE_SUFFIX));
        let sources = if server { SERVER } else { EDITOR };
        launch::build_tool(&work, &program, sources.iter().copied())?;
        outcome(run(program).map_err(|e| format!("cannot start project tool: {e}"))?)
    };
    #[cfg(rv_scanner)]
    { super::scanner::rv_project_session(server, staged, fresh) }
    #[cfg(not(rv_scanner))]
    {
        if server {
            if let Some(result) = staged() { return result; }
        }
        fresh()
    }
}
