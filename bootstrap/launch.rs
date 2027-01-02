// SPDX-License-Identifier: GPL-3.0-only
//! Project creation and native execution with no shell.
use super::{check_output, Result};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "snapshot_file.rs"]
mod snapshot_file;
#[path = "work.rs"]
mod work;
pub(super) use work::{FileComparison, Work};
#[path = "starters.rs"]
mod starters;
#[path = "exercises.rs"]
mod exercises;
pub(super) use starters::controls as starter_controls;
pub(super) const FLIGHT_TEST: &[u8] = include_bytes!("starter_tests/flight_test.rv");

const USAGE: &str = "usage: rustv1 new --lantern [--template NAME] [--with-demo] [--with-tests] DIRECTORY | new --lantern --list [--json] | run [-O] [--tasks FILE] SOURCE... [-- ARG...] | preview [-O] [--frame N] SOURCE... -o IMAGE.png [-- ARG...]";

// Embedded tools share the scanner. Stage separate sources so each file
// can bring its own imports, aliases and diagnostics into the build.
pub(super) fn build_scanner_tool(
    work: &Work,
    output: &Path,
    sources: &[(&str, &str)],
) -> Result<()> {
    let scanner = [
        ("scanner.rv", include_str!("../compiler/scanner.rv")),
        ("integers.rv", include_str!("../compiler/integers.rv")),
    ];
    build_tool(work, output, sources.iter().chain(&scanner).copied())
}

// Stage only the trusted embedded sources. No project code is loaded by
// tools that require metadata or configuration but no RustV parser.
pub(super) fn build_tool<'a>(
    work: &Work,
    output: &Path,
    sources: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<()> {
    let mut args = vec!["build".into(), "--sdk-only".into()];
    for (name, source) in sources {
        let path = work.0.join(name);
        fs::write(&path, source).map_err(|e| format!("cannot stage {}: {e}", path.display()))?;
        args.push(path.into_os_string());
    }
    args.push("-o".into());
    args.push(output.as_os_str().to_owned());
    super::run_args(args, None)
}

// A native list describes the installed SDK. The other lists describe
// source imports accepted by the emitters, even before installing a target.
pub(super) fn list_modules(options: &[OsString]) -> Result<()> {
    use super::{json::quote, synchronous, web, STANDARD_MODULES};

    #[cfg(portable_sdk)]
    use super::targets::installed_modules;
    #[cfg(not(portable_sdk))]
    fn installed_modules() -> Result<Vec<&'static str>> {
        let subset = super::capabilities::command_modules()?;
        Ok(STANDARD_MODULES.iter().filter_map(|&(name, _)| {
            subset.is_none_or(|modules| modules.contains(name)).then_some(name)
        }).collect())
    }

    let embedded = || {
        STANDARD_MODULES
            .iter()
            .filter_map(|&(name, _)| synchronous::supports(name).then_some(name))
            .collect::<Vec<_>>()
    };
    let array = |names: &[&str]| {
        names
            .iter()
            .map(|name| quote(name))
            .collect::<Vec<_>>()
            .join(",")
    };
    let output = match options {
        [] => installed_modules()?.join("\n"),
        [flag] if flag == "--sync" => embedded().join("\n"),
        [flag] if flag == "--web" => web::MODULES.join("\n"),
        [flag] if flag == "--json" => format!(
            "{{\"native\":[{}],\"synchronous\":[{}],\"compiledWeb\":[{}]}}",
            array(&installed_modules()?),
            array(&embedded()),
            array(web::MODULES)
        ),
        _ => return Err("usage: rustv --modules [--sync | --web | --json]".into()),
    };
    super::write_info(output)
}

#[cfg(not(portable_sdk))]
pub(super) fn help() -> String {
    format!(
        "RustV {}

Run programs and export to the web
  rustv1 new --lantern --list [--json]
  rustv1 new --lantern [--template NAME] [--with-demo] [--with-tests] DIRECTORY
  rustv1 run [-O] [--tasks FILE] [--record FILE.json | --replay FILE.json] PROJECT [-- ARG...]
  rustv1 preview [-O] [--replay FILE.json] [--frame N] PROJECT -o IMAGE.png [-- ARG...]
  rustv1 web [--playground] [--controls TEXT] [--replay FILE.json] PROJECT -o GAME.html [-- ARG...]
  rustv1 web [--playground] --console [-O | -O3] [--simd] PROJECT -o REPORT.html [-- ARG...]
  rustv1 web [--console [-O | -O3] [--simd]] PROJECT -o APP.wasm

PROJECT can be a directory with main.rv or one or more source files.
The core SDK can create, type-check and test Lantern games.
--with-tests adds sample cases for rustv test and rustv play --tests.
--with-demo adds demo.json for templates marked [demo] in --list.
Preview saves the last lantern.frame canvas of a still drawing.
Games use frame zero with idle input or the final frame of a replay.
Recording saves game input, including key names and text, to a new file.
Windows, recordings and previews require the Lantern SDK.
With --playground, export a project using the offline manual in site/
next to rustv1 or in RUSTV_DOCS. The HTML includes source and embedded files.
Compiled web builds need the Lantern Web target. HTML includes any replay.
Use --console for text programs with arguments and standard input.
For the standalone console component, use -O for compact code or -O3 for speed.
Add --simd for WebAssembly SIMD on compatible targets.

Compile
  rustv1 check [--lib] PROJECT
    Type-check without linking or running. Use --lib for files without main.
  rustv1 build [--sdk-only] [-O] SOURCE... -o PROGRAM
    --sdk-only rejects use rust imports before Cargo runs.
  rustv1 build [-O] --lantern-host HOST.rv|DIRECTORY|HOST.rs [--test] SOURCE... -o PROGRAM
  rustv1 build [-O] --sdl-host|--lantern-host FILE.rv|DIRECTORY [--test] -o PROGRAM
  rustv1 build-lib SOURCE... -o LIBRARY.a
  rustv1 emit-header SOURCE... -o HEADER.h
  {}
  rustv1 emit-module SOURCE.rv -o MODULE.rs

Port a Cargo project (local Rust toolchain)
  rustv1 project import SOURCE -o DIRECTORY [--keep-lowered]
  rustv1 project emit PROJECT -o DIRECTORY [--modules-only]
  rustv1 project verify DIRECTORY
  rustv1 project stage DIRECTORY
  rustv1 project generate-lockfile DIRECTORY [-- --offline]
  rustv1 project build|check|test|run DIRECTORY [-- CARGO_ARGS...]

Inspect the SDK
  rustv1 --modules [--sync | --web | --json]
  rustv1 --version | --lantern | --sdl",
        include_str!("../VERSION").trim(),
        super::synchronous::USAGE,
    )
}

#[cfg(rv_scanner)]
use super::scanner::rv_NewProject as NewProject;

#[cfg(not(rv_scanner))]
#[allow(non_camel_case_types)]
enum NewProject<P, T> {
    v_Plain(P, bool),
    v_Application(P, String),
    v_Form(P, bool),
    v_Exercise(Option<(String, P)>),
    v_Catalog(bool),
    v_Lantern(P, T, bool, bool),
}

type Start = NewProject<PathBuf, &'static starters::Starter>;

fn directory(arg: &OsStr) -> Option<PathBuf> {
    (!arg.is_empty() && !arg.as_encoded_bytes().starts_with(b"-")).then(|| PathBuf::from(arg))
}

#[cfg(rv_scanner)]
fn project_start(args: &[OsString]) -> Result<Start> {
    use super::scanner::{rv_new_project, RvList};
    // Invalid UTF-8 cannot be a flag or an exercise name. Template
    // diagnostics and all directory operations still use the native word.
    let words = args.iter().map(|arg| arg.to_str().unwrap_or("").to_owned()).collect();
    rv_new_project(
        RvList::new(words), USAGE.into(), exercises::USAGE.into(),
        |i| directory(&args[i as usize]),
        |i| starters::find(i.map_or(OsStr::new("glow"), |i| args[i as usize].as_os_str())),
    )
}

#[cfg(not(rv_scanner))]
fn project_start(args: &[OsString]) -> Result<Start> {
    let dir = |path: &OsStr| directory(path).ok_or_else(|| "expected a project directory".to_owned());
    match args.first().and_then(|key| key.to_str()) {
        Some(key) if starters::application(key).is_some() => match &args[1..] {
            [path] => Ok(Start::v_Application(dir(path)?, key.to_owned())),
            _ => Err(format!("usage: rustv new {key} DIRECTORY")),
        },
        Some("--form") => match &args[1..] {
            [path] => Ok(Start::v_Form(dir(path)?, false)),
            [flag, path] if flag == "--web" => Ok(Start::v_Form(dir(path)?, true)),
            _ => Err("usage: rustv new --form [--web] DIRECTORY".into()),
        },
        Some("--exercise") => match &args[1..] {
            [option] if option == "--list" => Ok(Start::v_Exercise(None)),
            [name, path] if !name.is_empty() && !name.as_encoded_bytes().starts_with(b"-") => {
                let name = name.to_str().ok_or(exercises::USAGE)?;
                let root = directory(path).ok_or(exercises::USAGE)?;
                Ok(Start::v_Exercise(Some((name.to_owned(), root))))
            }
            _ => Err(exercises::USAGE.into()),
        },
        Some("--lantern") => {
            let mut options = args[1..].to_vec();
            if flag(&mut options, "--list")? {
                let json = flag(&mut options, "--json")?;
                if !options.is_empty() { return Err(USAGE.into()); }
                return Ok(Start::v_Catalog(json));
            }
            let name = option(&mut options, "--template")?.unwrap_or_else(|| "glow".into());
            let starter = starters::find(&name)?;
            let demo = flag(&mut options, "--with-demo")?;
            let tests = flag(&mut options, "--with-tests")?;
            let [path] = options.as_slice() else { return Err(USAGE.into()); };
            Ok(Start::v_Lantern(directory(path).ok_or(USAGE)?, starter, demo, tests))
        }
        _ => match args {
            [path] => Ok(Start::v_Plain(dir(path)?, false)),
            [flag, path] if flag == "--lib" => Ok(Start::v_Plain(dir(path)?, true)),
            _ => Err("usage: rustv new [--lib | --web | --ui | --ai | --sqlite | --iot | --os | --arduino | --lantern | --form [--web] | --exercise NAME] DIRECTORY".into()),
        },
    }
}

pub(super) fn new(args: &[OsString]) -> Result<()> {
    match project_start(args)? {
        Start::v_Plain(root, lib) => {
            let dir = root.as_path();
            if lib {
                starters::create(dir, vec![
                    ("lib.rv", b"fn double(int value) -> int {\n    return value * 2;\n}\n"),
                    ("lib_test.rv", b"use std test;\n\nfn test_double() {\n    test.equal(double(21), 42);\n}\n"),
                ])?;
                println!("Check with rustv check --lib {dir:?}\nRun tests with rustv test {dir:?}");
            } else {
                starters::create(dir, vec![("main.rv", b"fn main() {\n    print(\"Hello, RustV!\");\n}\n")])?;
                println!("Run with rustv run {dir:?}");
            }
        }
        Start::v_Application(dir, key) => {
            let (source, guide) = starters::application(&key).ok_or("unknown project starter")?;
            starters::create(&dir, vec![("README.md", guide), ("main.rv", source)])?;
            println!("Created {key} project in {dir:?}. Read README.md for the build and run commands.");
        }
        Start::v_Form(dir, web) => {
            starters::create_form(&dir, web)?;
            println!("In {dir:?}, edit with rustv run designer and start the app with rustv run.");
            if web {
                println!("Open the local address printed by the server. The visual editor needs Lantern.");
            } else {
                println!("The desktop app and visual editor use the Lantern SDK.");
            }
        }
        Start::v_Exercise(selected) => exercises::create(
            selected.as_ref().map(|(name, path)| (name.as_str(), path.as_path())),
        )?,
        Start::v_Catalog(json) => starters::catalog(json)?,
        Start::v_Lantern(project, starter, demo, tests) => {
            create_lantern(&project, starter, demo, tests)?;
        }
    }
    Ok(())
}

#[cfg(rv_scanner)]
fn create_lantern(project: &Path, starter: &starters::Starter, demo: bool, tests: bool) -> Result<()> {
    starter.create(project, demo, tests)?;
    super::write_info(super::scanner::rv_starter_guide(
        format!("{project:?}"), demo.then(|| format!("{:?}", project.join("demo.json"))), tests,
    ))
}

#[cfg(not(rv_scanner))]
fn create_lantern(project: &Path, starter: &starters::Starter, demo: bool, tests: bool) -> Result<()> {
    starter.create(project, demo, tests)?;
    let replay = if demo {
        format!(" --replay {:?}", project.join("demo.json"))
    } else {
        String::new()
    };
    println!("Check with rustv1 check {project:?}");
    if tests {
        println!("Run tests with rustv test {project:?}");
        println!("Play with live tests using rustv play {project:?} --tests");
    } else {
        println!("Play and reload in a browser with rustv play {project:?}");
    }
    println!("Share a single HTML file with rustv package {project:?}");
    println!("Open main.rv in the HTML playground. Add any project assets under Files.");
    println!("Export with the offline manual using rustv1 web --playground{replay} {project:?} -o game.html");
    println!("Play with the Lantern SDK using rustv1 run {project:?}");
    println!("Save a frame with rustv1 preview{replay} {project:?} -o preview.png");
    println!("Build with the Lantern Web SDK using rustv1 web{replay} {project:?} -o game.html");
    Ok(())
}

#[cfg(rv_scanner)]
fn flag(args: &mut Vec<OsString>, key: &str) -> Result<bool> {
    let pos = super::scanner::rv_launch_flag(args.len() as u64, key.into(), |i| args[i as usize] == key)?;
    if let Some(i) = pos { args.remove(i as usize); }
    Ok(pos.is_some())
}

#[cfg(not(rv_scanner))]
fn flag(args: &mut Vec<OsString>, key: &str) -> Result<bool> {
    let count = args.len();
    args.retain(|arg| arg != key);
    match count - args.len() {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(format!("duplicate {key}")),
    }
}

#[cfg(rv_scanner)]
pub(super) fn option_words(args: &[OsString]) -> super::scanner::RvList<String> {
    // Only switches need a spelling. An opaque argument starting with a
    // dash must still receive the same diagnostic as an unknown option.
    let flags = args.iter().map(|s| {
        if s.as_encoded_bytes().starts_with(b"-") {
            s.to_str().unwrap_or("-").to_owned()
        } else {
            String::new()
        }
    }).collect();
    super::scanner::RvList::from_vec(flags)
}

#[cfg(rv_scanner)]
pub(super) fn option(args: &mut Vec<OsString>, key: &str) -> Result<Option<OsString>> {
    let at = super::scanner::rv_launch_value(args.len() as u64, key.into(), |i| args[i as usize] == key)?;
    Ok(at.map(|index| {
        args.remove(index as usize);
        args.remove(index as usize)
    }))
}

#[cfg(not(rv_scanner))]
pub(super) fn option(args: &mut Vec<OsString>, key: &str) -> Result<Option<OsString>> {
    if let Some(index) = args.iter().position(|arg| arg == key) {
        if index + 1 == args.len() {
            return Err(format!("expected a value after {key}"));
        }
        args.remove(index);
        let value = args.remove(index);
        if args.iter().any(|arg| arg == key) {
            return Err(format!("duplicate {key}"));
        }
        Ok(Some(value))
    } else {
        Ok(None)
    }
}

#[cfg(not(rv_scanner))]
struct RunOptions {
    preview: bool,
    optimize: bool,
    selection: Vec<OsString>,
    program_args: Vec<OsString>,
    snapshot: Option<PathBuf>,
    replay: Option<PathBuf>,
    record: Option<PathBuf>,
    capture: Option<(PathBuf, Option<u64>)>,
}

#[cfg(rv_scanner)]
pub(super) fn run(args: Vec<OsString>) -> Result<()> {
    use super::scanner::{self, rv_LaunchCommand, rv_LaunchWord as Word, RvList};
    let words = args.iter().map(|s| s.to_str().unwrap_or("").to_owned()).collect();
    let path = |i: u64| Path::new(&args[i as usize]);
    let plan = scanner::rv_launch_plan(
        RvList::new(words), USAGE.into(),
        |i| path(i).symlink_metadata().is_ok(),
        |i| path(i).is_file(),
        |i, j| path(i) == path(j),
        |i| path(i).display().to_string(),
    )?;
    let mut sources: Vec<_> = plan.p_selection.as_slice().iter().map(|&i| args[i as usize].clone()).collect();
    super::workspace::expand(&mut sources, plan.p_output.map(path))?;
    let driver = super::driver_path()?;
    scanner::rv_launch_check(
        plan.clone(), sources.len() as u64,
        || Ok(super::lantern_target(driver.parent().ok_or("missing compiler directory")?, "lantern-engine")
            .join("librustv_visual.rlib").is_file()),
        |i, out| check_output(path(i), path(out)),
        |i, out| check_output(Path::new(&sources[i as usize]), path(out)),
        |out| path(out).symlink_metadata().is_ok_and(|meta| !meta.is_file()),
    )?;

    let work = Work::new(&std::env::temp_dir())?;
    let word = |value| match value {
        Word::v_Literal(s) => OsString::from(s),
        Word::v_Original(i) => args[i as usize].clone(),
        Word::v_Temporary(s) => work.0.join(s).into_os_string(),
    };
    let command = |exe: &Path, spec: rv_LaunchCommand| {
        let mut cmd = Command::new(exe);
        cmd.args(spec.p_arguments.into_vec().into_iter().map(word));
        for (key, value) in spec.p_environment.into_vec() {
            match value {
                Some(v) => cmd.env(key, word(v)),
                None => cmd.env_remove(key),
            };
        }
        cmd.status()
    };
    let code = scanner::rv_launch_execute(
        plan, args.len() as u64, std::env::consts::EXE_SUFFIX.into(),
        |spec| command(&driver, spec).map(|s| s.success())
            .map_err(|e| format!("cannot start compiler: {e}")),
        |exe, spec| command(&work.0.join(exe), spec).map(|s| s.code().unwrap_or(1) as u32 as u64)
            .map_err(|e| format!("cannot start program: {e}")),
        |file| work.0.join(file).is_file(),
        |file, out, replace| publish(&work.0.join(file), path(out), replace),
    )?;
    drop(work);
    if code != 0 { std::process::exit(code as i32); }
    Ok(())
}

#[cfg(not(rv_scanner))]
fn run_options(mut args: Vec<OsString>) -> Result<RunOptions> {
    let preview = args.remove(0) == "preview";
    let program_args = if let Some(i) = args.iter().position(|arg| arg == "--") {
        let tail = args.split_off(i + 1);
        args.pop();
        tail
    } else {
        vec![]
    };
    let optimize = args.first().is_some_and(|s| s == "-O" || s == "--optimize");
    if optimize {
        args.remove(0);
    }
    let snapshot = option(&mut args, "--tasks")?.map(PathBuf::from);
    if let Some(file) = &snapshot {
        if preview || file.symlink_metadata().is_ok() {
            return Err("use run --tasks with a new snapshot file".into());
        }
    }
    let replay = option(&mut args, "--replay")?.map(PathBuf::from);
    let record = option(&mut args, "--record")?.map(PathBuf::from);
    if let Some(file) = &record {
        if snapshot.as_ref() == Some(file) {
            return Err("choose separate task and recording files".into());
        }
        if preview || replay.is_some() {
            return Err("use --record with run and live input".into());
        }
        if file.symlink_metadata().is_ok() {
            return Err(format!(
                "choose a new recording file. {} already exists",
                file.display()
            ));
        }
    }
    if let Some(file) = &replay {
        if !file.is_file() {
            return Err(format!("cannot read replay {}", file.display()));
        }
    }
    let capture = if preview {
        let path = PathBuf::from(option(&mut args, "-o")?.ok_or(USAGE)?);
        let index = option(&mut args, "--frame")?
            .map(|value| {
                value
                    .to_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or("expected a non-negative frame number")
            })
            .transpose()?;
        Some((path, index))
    } else {
        None
    };
    if args.iter().any(|s| s == "-o" || s == "--frame") {
        return Err(USAGE.into());
    }
    Ok(RunOptions { preview, optimize, selection: args, program_args, snapshot, replay, record, capture })
}

#[cfg(not(rv_scanner))]
pub(super) fn run(args: Vec<OsString>) -> Result<()> {
    let RunOptions { preview, optimize, selection, program_args, snapshot, replay, record, capture } =
        run_options(args)?;
    // Send the original project selection to the compiler. A flattened
    // source list loses package ownership and the --locked verification.
    let mut args = selection.clone();
    super::workspace::expand(&mut args, capture.as_ref().map(|(file, _)| file.as_path()))?;
    let driver = super::driver_path()?;
    if (preview || record.is_some() || replay.is_some())
        && !super::lantern_target(driver.parent().ok_or("missing compiler directory")?, "lantern-engine")
            .join("librustv_visual.rlib")
            .is_file()
    {
        return Err("preview, recording and replay need the Lantern SDK".into());
    }
    if let Some((output, _)) = &capture {
        if let Some(file) = &replay {
            check_output(file, output)?;
        }
        for source in &args {
            check_output(Path::new(source), output)?;
        }
        if output.symlink_metadata().is_ok_and(|meta| !meta.is_file()) {
            return Err("preview output must be a regular file".into());
        }
    }
    let work = Work::new(&std::env::temp_dir())?;
    let program = work
        .0
        .join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let mut build = Command::new(driver);
    if let Some((preview, _)) = &capture {
        // Protect asset inputs even though the child compiles to a
        // temporary executable before we install the requested PNG.
        build.env("RUSTV_LANTERN_PREVIEW_FILE", preview);
    }
    build.arg("build");
    if optimize {
        build.arg("-O");
    }
    let status = build
        .args(&selection)
        .arg("-o")
        .arg(&program)
        .status()
        .map_err(|e| format!("cannot start compiler: {e}"))?;
    if !status.success() {
        return Err("build failed".into());
    }

    let mut app = Command::new(&program);
    app.args(program_args);
    if let Some(file) = snapshot { app.env("RUSTV_TASK_SNAPSHOT", file); }
    let png = work.0.join("frame.png");
    let tape = work.0.join("recording.json");
    if record.is_some() {
        app.env("RUSTV_LANTERN_RECORD", &tape);
    }
    if let Some(source) = replay {
        app.env("RUSTV_LANTERN_REPLAY", source);
    }
    if let Some((_, index)) = &capture {
        app.env_remove("RUSTV_LANTERN_PREVIEW_FRAME");
        if let Some(index) = index {
            app.env("RUSTV_LANTERN_PREVIEW_FRAME", index.to_string());
        }
        app.env("RUSTV_LANTERN_PREVIEW_FILE", &png);
    }
    let status = app
        .status()
        .map_err(|e| format!("cannot start program: {e}"))?;
    if !status.success() {
        drop(work);
        std::process::exit(status.code().unwrap_or(1));
    }
    let artifact = capture
        .map(|(out, _)| (out, png, true))
        .or_else(|| record.map(|out| (out, tape, false)));
    if let Some((out, source, replace)) = artifact {
        if !source.is_file() {
            return Err(
                "no frame was drawn. Use lantern.frame for a drawing or lantern.run or lantern.sketch for a game".into(),
            );
        }
        publish(&source, &out, replace)?;
    }
    Ok(())
}

fn publish(source: &Path, out: &Path, replace: bool) -> Result<()> {
    // An existing image survives compilation errors and failed callbacks.
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new(OsStr::new(".")));
    let staging = Work::new(parent)?;
    let file = staging.0.join("result");
    fs::copy(source, &file)
        .and_then(|_| {
            if replace {
                fs::rename(file, out)
            } else {
                fs::hard_link(file, out)
            }
        })
        .map_err(|e| format!("cannot write {}: {e}", out.display()))
}

// The Rust seed can inspect snapshots before the compiler components exist.
#[cfg(not(rv_scanner))]
mod task_report {
    pub(super) fn rv_task_source(source: Option<(String, u64, u64, String)>) -> String {
        let Some((file, line, column, name)) = source else { return "unknown source".into() };
        format!("{file}:{line}:{column} in {name}")
    }

    pub(super) fn rv_task_summary(pid: u64, finished: bool, live: u64, omitted: u64) -> String {
        let state = if finished { "finished" } else { "running" };
        format!("RustV process {pid} ({state})  {live} live tasks  {omitted} omitted")
    }

    pub(super) fn rv_task_owner(id: u64, parent: Option<(u64, String)>) -> String {
        match parent {
            Some((owner, site)) => format!("task {id}  parent {owner}  spawned at {site}"),
            None => format!("task {id}  root"),
        }
    }

    pub(super) fn rv_task_wait(
        wait: Option<(String, u64, String)>,
        queue: Option<(u64, u64)>,
    ) -> String {
        let Some((operation, ms, site)) = wait else { return "  no recorded wait".into() };
        let counts = match queue {
            Some((used, capacity)) => format!("  queue {used}/{capacity}"),
            None => String::new(),
        };
        format!("  {operation}  {ms} ms{counts}  at {site}")
    }
}

/// Show one immutable sample. The application replaces the snapshot
/// atomically, so multiple terminals can read the same live program.
pub(super) fn tasks(args: &[OsString]) -> Result<()> {
    use super::json::parse;
    #[cfg(not(rv_scanner))]
    use super::json::{self, Value};
    use std::io::Read;
    const HELP: &str = "usage: rustv tasks [--json] FILE";
    #[cfg(not(rv_scanner))]
    fn label(site: &Value) -> Result<String> {
        let source = match site {
            json::Null => None,
            site => Some((
                site.field("file")?.text()?.escape_debug().to_string(),
                site.field("line")?.uint()? as u64,
                site.field("column")?.uint()? as u64,
                site.field("function")?.text()?.escape_debug().to_string(),
            )),
        };
        Ok(task_report::rv_task_source(source))
    }
    let mut args = args.to_vec();
    let json = flag(&mut args, "--json")?;
    let [path] = args.as_slice() else { return Err(HELP.into()) };
    if path == "--help" || path == "-h" { println!("{HELP}"); return Ok(()); }
    let mut bytes = Vec::new();
    let limit = 8 * 1024 * 1024;
    snapshot_file::access(|| fs::File::open(path))
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("cannot read task snapshot: {e}"))?;
    if bytes.len() > limit as usize { return Err("task snapshot exceeds 8 MiB".into()); }
    let data = parse(&bytes)?;
    #[cfg(rv_scanner)]
    {
        super::scanner::rv_task_report(data, json, usize::MAX as u64,
            |name| name.escape_debug().to_string(), |line| println!("{line}"))?;
        if json {
            print!("{}", String::from_utf8(bytes).map_err(|_| "expected a UTF-8 snapshot")?);
        }
        Ok(())
    }
    #[cfg(not(rv_scanner))]
    {
        if data.field("schema")?.uint()? != 1 { return Err("unknown task snapshot version".into()); }
        let tasks = data.field("tasks")?.list()?;
        let pid = data.field("pid")?.uint()?;
        let omitted = data.field("omitted")?.uint()?;
        if json {
            print!("{}", String::from_utf8(bytes).map_err(|_| "expected a UTF-8 snapshot")?);
            return Ok(());
        }
        let finished = matches!(data.field("finished")?, json::Bool(true));
        println!("{}", task_report::rv_task_summary(pid as u64, finished, tasks.len() as u64, omitted as u64));
        for task in tasks {
            let id = task.field("id")?.uint()?;
            let parent = match task.field("parent")? {
                json::Null => None,
                n => Some((n.uint()? as u64, label(task.field("spawn")?)?)),
            };
            println!("{}", task_report::rv_task_owner(id as u64, parent));
            let wait = task.field("wait")?;
            let (wait, queue) = if matches!(wait, json::Null) {
                (None, None)
            } else {
                let operation = wait.field("operation")?.text()?.escape_debug().to_string();
                let ms = wait.field("milliseconds")?.uint()?;
                let site = label(wait.field("site")?)?;
                let queue = match wait.optional("capacity")? {
                    Some(n) => Some((wait.field("queued")?.uint()? as u64, n.uint()? as u64)),
                    None => None,
                };
                (Some((operation, ms as u64, site)), queue)
            };
            println!("{}", task_report::rv_task_wait(wait, queue));
        }
        Ok(())
    }
}
