// SPDX-License-Identifier: GPL-3.0-only
//! Project creation and native execution with no shell.
use super::{check_output, Result};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "starters.rs"]
mod starters;
#[path = "exercises.rs"]
mod exercises;
pub(super) use starters::controls as starter_controls;
pub(super) const FLIGHT_TEST: &[u8] = include_bytes!("starter_tests/flight_test.rv");

const USAGE: &str = "usage: rustv1 new --lantern [--template NAME] [--with-demo] [--with-tests] DIRECTORY | new --lantern --list [--json] | run [-O] SOURCE... [-- ARG...] | preview [-O] [--frame N] SOURCE... -o IMAGE.png [-- ARG...]";

// A native list describes the installed SDK. The other lists describe
// source imports accepted by the emitters, even before installing a target.
pub(super) fn list_modules(options: &[OsString]) -> Result<()> {
    use super::{json::quote, synchronous, web, STANDARD_MODULES};
    use std::io::Write;

    #[cfg(portable_sdk)]
    use super::targets::installed_modules;
    #[cfg(not(portable_sdk))]
    fn installed_modules() -> Result<Vec<&'static str>> {
        Ok(STANDARD_MODULES.iter().map(|&(name, _)| name).collect())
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
    match writeln!(std::io::stdout().lock(), "{output}") {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(not(portable_sdk))]
pub(super) fn help() {
    println!(
        "RustV {}

Run programs and export to the web
  rustv1 new --lantern --list [--json]
  rustv1 new --lantern [--template NAME] [--with-demo] [--with-tests] DIRECTORY
  rustv1 run [-O] [--record FILE.json | --replay FILE.json] PROJECT [-- ARG...]
  rustv1 preview [-O] [--replay FILE.json] [--frame N] PROJECT -o IMAGE.png [-- ARG...]
  rustv1 web [--playground] [--controls TEXT] [--replay FILE.json] PROJECT -o GAME.html [-- ARG...]
  rustv1 web [--playground] --console PROJECT -o REPORT.html [-- ARG...]
  rustv1 web [--console] PROJECT -o APP.wasm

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

Compile
  rustv1 check [--lib] PROJECT
    Type-check without linking or running. Use --lib for files without main.
  rustv1 build [--sdk-only] [-O] SOURCE... -o PROGRAM
    --sdk-only rejects use rust imports before Cargo runs.
  rustv1 build [-O] --lantern-host HOST.rs [--test] SOURCE... -o PROGRAM
  rustv1 build-lib SOURCE... -o LIBRARY.a
  rustv1 emit-header SOURCE... -o HEADER.h
  rustv1 emit-sync [--source-map] [--inline|--slices] SOURCE... -o MODULE.rs
  rustv1 emit-module SOURCE.rv -o MODULE.rs

Port a Cargo project (local Rust toolchain)
  rustv1 project import SOURCE -o DIRECTORY
  rustv1 project emit PROJECT -o DIRECTORY [--modules-only]
  rustv1 project verify DIRECTORY
  rustv1 project stage DIRECTORY
  rustv1 project build|check|test|run DIRECTORY [-- CARGO_ARGS...]

Inspect the SDK
  rustv1 --modules [--sync | --web | --json]
  rustv1 --version | --lantern | --sdl",
        include_str!("../VERSION").trim()
    );
}

pub(super) fn new(args: &[OsString]) -> Result<()> {
    if args.first().is_some_and(|arg| arg == "--exercise") {
        return exercises::create(&args[1..]);
    }
    if args.first().is_none_or(|arg| arg != "--lantern") {
        let (path, lib) = match args {
            [dir] => (dir, false),
            [flag, dir] if flag == "--lib" => (dir, true),
            _ => return Err("usage: rustv new [--lib | --lantern | --exercise NAME] DIRECTORY".into()),
        };
        if path.is_empty() || path.as_encoded_bytes().starts_with(b"-") {
            return Err("expected a project directory".into());
        }
        let dir = Path::new(path);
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
        return Ok(());
    }
    let mut options = args[1..].to_vec();
    if flag(&mut options, "--list")? {
        let json = flag(&mut options, "--json")?;
        if !options.is_empty() {
            return Err(USAGE.into());
        }
        if json {
            starters::list_json();
        } else {
            starters::list();
        }
        return Ok(());
    }
    let name = option(&mut options, "--template")?.unwrap_or_else(|| "glow".into());
    let starter = starters::find(&name)?;
    let demo = flag(&mut options, "--with-demo")?;
    let tests = flag(&mut options, "--with-tests")?;
    if options.len() != 1 || options[0].is_empty() || options[0].as_encoded_bytes().starts_with(b"-") {
        return Err(USAGE.into());
    }
    let project = Path::new(&options[0]);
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

// A unique directory also contains the compiler's temporary outputs. Never
// reuse another process's directory or place a binary beside a user's sources.
pub(super) struct Work(pub(super) PathBuf);

impl Work {
    pub(super) fn new(parent: &Path) -> Result<Self> {
        Self::stage(parent, None)
    }

    // rustc tracks the entire output path in its incremental dependency
    // graph. Prefer a repeatable directory when caching, but only if this
    // invocation created it. A busy or stale name forces a private fallback.
    pub(super) fn stage(parent: &Path, key: Option<&Path>) -> Result<Self> {
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        if let Some(key) = key {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            key.hash(&mut hasher);
            let dir = parent.join(format!(".rustv-build-{:016x}", hasher.finish()));
            match builder.create(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
                Err(e) => return Err(format!("cannot create {}: {e}", dir.display())),
            }
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        for n in 0..64 {
            let dir = parent.join(format!(".rustv-{}-{stamp}-{n}", std::process::id()));
            match builder.create(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("cannot create {}: {e}", dir.display())),
            }
        }
        Err("cannot choose a temporary build directory".into())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn flag(args: &mut Vec<OsString>, key: &str) -> Result<bool> {
    let count = args.len();
    args.retain(|arg| arg != key);
    match count - args.len() {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(format!("duplicate {key}")),
    }
}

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

pub(super) fn run(mut args: Vec<OsString>) -> Result<()> {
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
    let replay = option(&mut args, "--replay")?.map(PathBuf::from);
    let record = option(&mut args, "--record")?.map(PathBuf::from);
    if let Some(file) = &record {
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
        .args(&args)
        .arg("-o")
        .arg(&program)
        .status()
        .map_err(|e| format!("cannot start compiler: {e}"))?;
    if !status.success() {
        return Err("build failed".into());
    }

    let mut app = Command::new(&program);
    app.args(program_args);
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
        // An existing image survives compilation errors and failed callbacks.
        let parent = out
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new(OsStr::new(".")));
        let staging = Work::new(parent)?;
        let file = staging.0.join("result");
        fs::copy(&source, &file)
            .and_then(|_| {
                if replace {
                    fs::rename(file, &out)
                } else {
                    fs::hard_link(file, &out)
                }
            })
            .map_err(|e| format!("cannot write {}: {e}", out.display()))?;
    }
    Ok(())
}
