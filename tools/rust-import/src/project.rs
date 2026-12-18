// SPDX-License-Identifier: GPL-3.0-only
//! Work on a fresh staging tree. Native compilation is always explicit:
// importing and checking syntax do not execute package code.
use crate::project_syntax as syntax;
#[path = "project_cache.rs"]
mod cache;
#[path = "project_diagnostics.rs"]
mod diagnostics;
#[path = "project_workers.rs"]
mod workers;
#[path = "project_workspace.rs"]
mod workspace;
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const HELP: &str = "rustv1 project import SOURCE -o NEW_DIRECTORY [--keep-lowered]
rustv1 project emit PROJECT -o NEW_DIRECTORY [--modules-only]
rustv1 project verify PROJECT
rustv1 project stage PROJECT
rustv1 project prepare PROJECT --pack DIR [PACK_OPTIONS]
rustv1 project build PROJECT --pack DIR --target-dir OUTPUT [PACK_OPTIONS]
rustv1 project build|check|test|run PROJECT [-- CARGO_ARGS...]
rustv1 project translate FILE.rs
rustv1 project lower FILE.rv";

pub fn run(args: Vec<OsString>) -> Result<(), String> {
    let action = args.first().and_then(|s| s.to_str()).unwrap_or("help");
    if matches!(action, "help" | "--help" | "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let root = Path::new(args.get(1).ok_or(HELP)?);
    match action {
        "translate" | "lower" if args.len() == 2 => {
            let code = read(root)?;
            let result = if action == "translate" {
                syntax::import(&code)
            } else {
                lower(root, &code, false)
            };
            print!(
                "{}",
                result.map_err(|err| format!("{}:{err}", root.display()))?
            );
            Ok(())
        }
        "import" | "emit" if args.len() == 4 && args[2] == "-o" => {
            let mode = if action == "import" {
                Conversion::Import
            } else {
                Conversion::Emit
            };
            convert(root, Some(Path::new(&args[3])), mode, false)
        }
        "import" if args.len() == 5 && args[2] == "-o" && args[4] == "--keep-lowered" => convert(
            root,
            Some(Path::new(&args[3])),
            Conversion::KeepLowered,
            false,
        ),
        "emit" if args.len() == 5 && args[2] == "-o" && args[4] == "--modules-only" => {
            convert(root, Some(Path::new(&args[3])), Conversion::Emit, true)
        }
        "verify" if args.len() == 2 => convert(root, None, Conversion::Emit, true),
        "stage" if args.len() == 2 => {
            let project = root
                .canonicalize()
                .map_err(|e| format!("{}: {e}", root.display()))?;
            let staged = workspace::Stage::prepare(&project)?;
            println!("{}", staged.root.display());
            Ok(())
        }
        "prepare" | "build"
            if args.len() > 2
                && args[2] != "--"
                && args[2..]
                    .iter()
                    .any(|arg| arg == "--pack" || arg.to_string_lossy().starts_with("--pack=")) =>
        {
            packed(action, root, &args[2..])
        }
        "build" | "test" | "run" | "check" if args.len() == 2 || args[2] == "--" => {
            cargo(action, root, args.get(3..).unwrap_or_default())
        }
        _ => Err(HELP.into()),
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

// A native import plus an explicit export requests the portable slice ABI.
// Regular synchronous functions can use borrowed windows with the full
// standard library. Ignore strings, comments and tokens inside groups.
fn slice_module(source: &str) -> bool {
    use proc_macro2::{TokenStream, TokenTree};
    let Ok(tokens) = source.parse::<TokenStream>() else {
        return false;
    };
    let mut tokens = tokens.into_iter().peekable();
    let mut native = false;
    let mut export = false;
    while let Some(token) = tokens.next() {
        if let TokenTree::Ident(word) = token {
            if let Some(TokenTree::Ident(next)) = tokens.peek() {
                native |= word == "use" && next == "native";
                export |= word == "export" && next == "fn";
            }
        }
    }
    native && export
}

// A Cargo module can be written entirely in regular, synchronous RustV.
// Compile it with the invoking stage of the compiler. Never interpret an
// arbitrary unmarked file as native code or quietly pass it through.
fn lower(path: &Path, source: &str, for_cargo: bool) -> Result<String, String> {
    if source.starts_with(syntax::HEADER) {
        return syntax::lower(source);
    }
    synchronous(path, source, for_cargo, None)
}

fn synchronous(
    path: &Path,
    source: &str,
    for_cargo: bool,
    map: Option<&mut Vec<u8>>,
) -> Result<String, String> {
    let compiler = match env::var_os("RUSTV_PROJECT_COMPILER") {
        Some(file) => PathBuf::from(file),
        None => env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(format!("rustv1{}", env::consts::EXE_SUFFIX)),
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT_MODULE: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_MODULE.fetch_add(1, Ordering::Relaxed);
    let scratch = env::temp_dir().join(format!("rustv-module-{}-{id}", std::process::id()));
    private_dir(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let output = scratch.join("module.rs");
    let mut command = Command::new(&compiler);
    command.arg("emit-sync");
    if for_cargo {
        command.arg("--for-cargo");
    }
    if map.is_some() {
        command.arg("--source-map");
    }
    if slice_module(source) {
        command.arg("--slices");
    }
    let result = command
        .arg(path)
        .arg("-o")
        .arg(&output)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", compiler.display()))
        .and_then(|child| {
            if child.status.success() {
                if let Some(map) = map {
                    *map = child.stdout;
                }
                read(&output)
            } else {
                Err(String::from_utf8_lossy(&child.stderr).into_owned())
            }
        });
    let _ = fs::remove_file(output);
    let _ = fs::remove_dir(scratch);
    result
}

fn files(root: &Path, sub: &Path, output: &mut Vec<PathBuf>) -> Result<(), String> {
    let directory = root.join(sub);
    for entry in fs::read_dir(&directory).map_err(|e| format!("{}: {e}", directory.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if matches!(
            name.to_str(),
            Some(".git" | ".rustv" | "target" | "node_modules" | "__pycache__")
        ) {
            continue;
        }
        let path = sub.join(&name);
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            files(root, &path, output)?;
        } else if kind.is_file() {
            output.push(path);
        } else {
            return Err(format!(
                "{}: expected a regular source file",
                path.display()
            ));
        }
    }
    Ok(())
}

enum Conversion<'a> {
    Import,
    KeepLowered,
    Emit,
    // The previous tree, if any, supplies unchanged generated files.
    Stage(Option<&'a Path>, Option<&'a cache::Index>),
}

fn convert(
    root: &Path,
    destination: Option<&Path>,
    mode: Conversion<'_>,
    modules_only: bool,
) -> Result<(), String> {
    let keep_lowered = matches!(mode, Conversion::KeepLowered);
    let importing = keep_lowered || matches!(mode, Conversion::Import);
    let for_cargo = matches!(mode, Conversion::Stage(..));
    let (previous, index) = match mode {
        Conversion::Stage(previous, index) => (previous, index),
        _ => (None, None),
    };
    let mut paths = Vec::new();
    files(root, Path::new(""), &mut paths)?;
    paths.sort();
    let mut translated = 0;
    let mut portable = 0;
    let mut pending = Vec::new();
    let mut failures = Vec::new();
    let extension = if importing { "rs" } else { "rv" };
    let format = if importing { "rv" } else { "rs" };
    let mut modules = Vec::new();
    for path in &paths {
        if !path.extension().is_some_and(|s| s == extension) {
            continue;
        }
        let other = path.with_extension(format);
        if root.join(&other).exists() {
            return Err(format!(
                "{}: output conflicts with {}",
                path.display(),
                other.display()
            ));
        }
        modules.push(path);
    }
    let converted = workers::translate(modules.len(), |i| {
        let input = root.join(modules[i]);
        let source = read(&input)?;
        let mut checked = None;
        let result = if importing {
            syntax::import_pair(&source).map(|(native, rebuilt)| {
                checked = keep_lowered.then_some(rebuilt);
                native
            })
        } else if let Some(index) = index.filter(|_| source.starts_with(syntax::HEADER)) {
            let old = previous.map(|root| root.join(modules[i].with_extension(format)));
            index.lower(&source, old.as_deref())
        } else {
            lower(&input, &source, for_cargo)
        };
        let synchronous = !importing && !source.starts_with(syntax::HEADER);
        // Verification does not need to retain the generated source text.
        Ok::<_, String>((
            synchronous,
            result.map(|code| destination.map(|_| (code, checked))),
        ))
    })?;
    for (path, conversion) in modules.into_iter().zip(converted) {
        let (synchronous, result) = conversion?;
        portable += usize::from(synchronous);
        match result {
            Ok(code) => {
                if let Some(code) = code {
                    pending.push(code);
                }
                translated += 1;
            }
            Err(err) => failures.push(format!("{}:{err}", path.display())),
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "{}\n{} files failed, {translated} passed",
            failures.join("\n"),
            failures.len()
        ));
    }
    if translated == 0 {
        return Err(format!("no .{extension} sources in {}", root.display()));
    }
    if let Some(dir) = destination {
        private_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut sources = pending.into_iter();
        for path in &paths {
            if modules_only && !path.extension().is_some_and(|s| s == extension) {
                continue;
            }
            let mut out = dir.join(path);
            fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
            let file = |out: &Path| {
                fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(out)
                    .map_err(|e| format!("{}: {e}", out.display()))
            };
            if path.extension().is_some_and(|s| s == extension) {
                out.set_extension(format);
                let (code, checked) = sources.next().unwrap();
                if let Some(bytes) = checked {
                    // Keep only module outputs. Normal discovery ignores .rustv
                    // so subsequent edits always use the editable sources.
                    let snapshot = dir.join(".rustv/lowered").join(path);
                    fs::create_dir_all(snapshot.parent().unwrap()).map_err(|e| e.to_string())?;
                    std::io::Write::write_all(&mut file(&snapshot)?, bytes.as_bytes())
                        .map_err(|e| e.to_string())?;
                }
                if let Some(old) = previous {
                    let old = old.join(path.with_extension(format));
                    if workspace::same_source(&old, code.as_bytes(), &out) {
                        continue;
                    }
                }
                std::io::Write::write_all(&mut file(&out)?, code.as_bytes())
                    .map_err(|e| e.to_string())?;
            } else {
                if let Some(old) = previous {
                    if workspace::same_file(&old.join(path), &root.join(path), &out) {
                        continue;
                    }
                }
                let mut input = fs::File::open(root.join(path)).map_err(|e| e.to_string())?;
                let mut output = file(&out)?;
                std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
                let permissions = input.metadata().map_err(|e| e.to_string())?.permissions();
                output
                    .set_permissions(permissions)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    eprintln!(
        "{}: {} native, {portable} synchronous RustV modules",
        root.display(),
        translated - portable
    );
    Ok(())
}

fn packed(action: &str, project: &Path, options: &[OsString]) -> Result<(), String> {
    let helper = env::current_exe()
        .map_err(|e| format!("cannot locate the native SDK: {e}"))?
        .with_file_name("native_pack.py");
    if !helper.is_file() || !helper.with_extension("rv").is_file() {
        return Err(
            "native packs require native_pack.py and native_pack.rv beside rustv-import".into(),
        );
    }
    let project = project
        .canonicalize()
        .map_err(|e| format!("{}: {e}", project.display()))?;
    // Keep the stage guard alive until the pack tool has finished reading
    // the workspace. Resolve the caller's relative options from the same cwd.
    let stage = workspace::Stage::prepare(&project)?;
    let python = if cfg!(windows) { "python" } else { "python3" };
    let status = Command::new(python)
        .arg(helper)
        .arg(action)
        .arg(&stage.root)
        .args(options)
        .status()
        .map_err(|e| format!("native packs require Python 3.11 or later: {e}"))?;
    if !status.success() {
        return Err(format!("native pack {action} failed ({status})"));
    }
    Ok(())
}

fn cargo(action: &str, project: &Path, args: &[OsString]) -> Result<(), String> {
    let project = project
        .canonicalize()
        .map_err(|e| format!("{}: {e}", project.display()))?;
    let scratch = project.join(".rustv");
    if !scratch.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        private_dir(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    }
    // An ancestor Cargo.toml with only .rv sources has no Cargo targets.
    // Keep the staged package out of Cargo's ancestor workspace search.
    let stage = if project
        .join("RustV.toml")
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        Some(workspace::Stage::prepare(&project)?)
    } else {
        None
    };
    let work = if let Some(stage) = &stage {
        stage.root.clone()
    } else {
        let work = env::temp_dir().join(format!("rustv-cargo-{}", std::process::id()));
        convert(&project, Some(&work), Conversion::Stage(None, None), false)?;
        work
    };
    let mut cargo = Command::new("cargo");
    cargo.arg(action);
    if action == "run" || stage.is_some() {
        // Preserve the application's working directory. Staged projects also
        // resolve local Cargo settings (e.g. relative CMake toolchain paths)
        // from the same directory for all four actions.
        cargo
            .current_dir(&project)
            .arg("--manifest-path")
            .arg(work.join("Cargo.toml"));
    } else {
        cargo.current_dir(&work);
    }
    // A test or app can build a separate Cargo project. Passing our cache
    // through the environment changes the child project's artifact paths
    // and can make nested invocations wait for the parent's build lock.
    let explicit_target = args
        .iter()
        .take_while(|arg| *arg != "--")
        .any(|arg| arg == "--target-dir" || arg.to_string_lossy().starts_with("--target-dir="));
    if !explicit_target {
        cargo.arg("--target-dir").arg(scratch.join("target"));
    }
    cargo.args(args).env_remove("CARGO_TARGET_DIR");
    let status = diagnostics::run(&mut cargo, args, &project, &work)
        .map_err(|e| format!("cannot run Cargo: {e}"))?;
    if status.success() {
        if stage.is_none() {
            fs::remove_dir_all(&work).map_err(|e| e.to_string())?;
        }
        Ok(())
    } else {
        Err(format!(
            "Cargo exited with {status}, generated modules in {}",
            work.display()
        ))
    }
}
