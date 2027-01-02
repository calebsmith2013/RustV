// SPDX-License-Identifier: GPL-3.0-only
//! Export a console program or Lantern application to a browser.
//! Only explicit inputs and assets referenced by the program enter the page.
#[path = "playground_export.rs"]
mod playground;
use playground::Playground;
pub(super) use playground::portable;
use super::launch::{option, starter_controls, Work};
use super::{bundled_compiler, check_output, compile_sources, Libraries, Result};
#[cfg(rv_scanner)]
use super::scanner;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const USAGE: &str = "usage: rustv1 web [--playground] [--console [-O | -O3] [--simd] | --controls TEXT] [--replay FILE.json] PROJECT -o APP.html [-- ARG...] | rustv1 web [--console [-O | -O3] [--simd]] PROJECT -o APP.wasm";
pub(super) const MODULES: &[&str] = &[
    "algorithms", "arduino", "atlas", "autodiff", "avi", "bigdecimal", "binary", "buffer", "bytes",
    "calendar", "case", "cbor", "collections", "color", "compression", "crc", "cron", "crypto",
    "csv", "datagrid", "decimal", "devices", "devicetree", "diff", "disk", "dsp", "editing", "elf",
    "encoding", "error", "fat", "firmware", "forms", "fuzzy", "geo", "graph", "grid", "hash",
    "hdf5", "history", "html", "http_stream", "humanize", "initrd", "io", "iter", "json", "layout", "math",
    "matrix", "modbus", "mqtt", "multiboot", "multipart", "music", "navigation", "neural",
    "numeric", "option", "packed", "packet", "pcm", "pe", "physics", "plot", "psf", "random",
    "ranges", "raster", "resample", "result", "safetensors", "sdl", "semver", "sensors", "seq",
    "sketch", "source", "sse", "stats", "storage", "strokes", "tar", "tensor", "text", "tokenizer",
    "tracing", "transformer", "tween", "uefi", "ui", "unicode", "url", "vision", "webapp", "wire",
];
const ENTRY: &str = include_str!("web_entry.rs");

#[cfg(rv_scanner)]
pub(super) fn encode(data: &[u8]) -> String {
    super::scanner::rv_web_payload(data.into())
}

#[cfg(not(rv_scanner))]
// The seed compiler is dependency-free. Only the Base64 alphabet enters the
// HTML template, even for arbitrary UTF-8 and program arguments.
pub(super) fn encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::with_capacity(data.len().div_ceil(3) * 4);
    for group in data.chunks(3) {
        let word = u32::from_be_bytes([
            0,
            group[0],
            *group.get(1).unwrap_or(&0),
            *group.get(2).unwrap_or(&0),
        ]);
        for i in 0..4 {
            let value = (word >> ((3 - i) * 6)) & 63;
            result.push(if i <= group.len() {
                TABLE[value as usize] as char
            } else {
                '='
            });
        }
    }
    result
}

#[cfg(not(rv_scanner))]
fn encoded_text(value: &OsStr) -> Result<String> {
    Ok(encode(
        value.to_str().ok_or("web inputs must be UTF-8")?.as_bytes(),
    ))
}

struct WebInputs {
    console: bool,
    args: String,
    hint: Option<String>,
    replay: Option<String>,
}

impl WebInputs {
    #[cfg(rv_scanner)]
    fn check(&self, libraries: &Libraries) -> Result<()> {
        scanner::rv_web_presentation(self.console, libraries.lantern, libraries.game_loop,
                                     libraries.canvas, self.replay.is_some())
    }

    #[cfg(not(rv_scanner))]
    fn check(&self, libraries: &Libraries) -> Result<()> {
        let visual = libraries.game_loop || libraries.canvas;
        if self.console && visual {
            return Err("omit --console to export a Lantern canvas or game loop".into());
        }
        if !self.console && (!libraries.lantern || !visual) {
            return Err("web builds need lantern.frame, lantern.sketch or lantern.run. Use rustv web --console for a text program".into());
        }
        if self.replay.is_some() && !libraries.game_loop {
            return Err("a still drawing has no input to replay".into());
        }
        Ok(())
    }

    fn use_starter_hint(&mut self, source: &str) {
        if !self.console && self.hint.is_none() {
            self.hint = starter_controls(source).map(|text| encode(text.as_bytes()));
        }
    }

    // Keep the field order used by the editor for identical standalone pages.
    #[cfg(rv_scanner)]
    fn fields(self, playground: bool) -> Vec<String> {
        scanner::rv_web_fields(self.args, self.console, playground, self.hint, self.replay)
            .as_slice().to_vec()
    }

    #[cfg(not(rv_scanner))]
    fn fields(self, playground: bool) -> Vec<String> {
        let mut fields = vec![format!("\"args\":[{}]", self.args)];
        if self.console {
            fields.push("\"console\":true".into());
        }
        if playground {
            fields.push("\"stdin\":\"\"".into());
        }
        if let Some(hint) = self.hint {
            fields.push(format!("\"hint\":\"{hint}\""));
        } else if playground {
            fields.push("\"hint\":\"\"".into());
        }
        if let Some(tape) = self.replay {
            fields.push(format!("\"replay\":\"{tape}\""));
        }
        fields
    }
}

fn options(
    args: &[OsString],
    controls: Option<OsString>,
    replay: Option<PathBuf>,
    output: &Path,
    playground: bool,
    console: bool,
) -> Result<WebInputs> {
    #[cfg(rv_scanner)]
    let values = scanner::rv_web_arguments(
        args.len() as u64, playground || console,
        |i| args[i as usize].len() as u64,
        |i| args[i as usize].to_str().map(|s| s.as_bytes().into()),
    )?;
    #[cfg(rv_scanner)]
    let hint = controls.map(|value| {
        scanner::rv_web_controls(value.len() as u64, || value.to_str().map(|s| s.as_bytes().into()))
    }).transpose()?;
    #[cfg(not(rv_scanner))]
    let (values, hint) = {
        let spaces = if playground || console { args.len().saturating_sub(1) } else { 0 };
        if args.len() > 256 || args.iter().map(|x| x.len()).sum::<usize>() + spaces > 32 * 1024 {
            return Err("use at most 256 arguments and 32 KiB of argument text".into());
        }
        let mut values = Vec::new();
        for arg in args {
            values.push(format!("\"{}\"", encoded_text(arg)?));
        }
        let hint = if let Some(value) = controls {
            if value.len() > 2048 {
                return Err("use at most 2048 bytes of controls text".into());
            }
            Some(encoded_text(&value)?)
        } else {
            None
        };
        (values.join(","), hint)
    };
    let replay = if let Some(path) = replay {
        check_output(&path, output)?;
        const LIMIT: u64 = 2 * 1024 * 1024;
        let mut data = String::new();
        fs::File::open(&path)
            .and_then(|f| f.take(LIMIT + 1).read_to_string(&mut data))
            .map_err(|e| format!("cannot read replay {}: {e}", path.display()))?;
        #[cfg(rv_scanner)]
        { Some(scanner::rv_web_replay(data.len() as u64, || data.as_bytes().into())?) }
        #[cfg(not(rv_scanner))]
        {
            if data.is_empty() || data.len() as u64 > LIMIT {
                return Err("web replay must contain 1 byte to 2 MiB of JSON".into());
            }
            Some(encode(data.as_bytes()))
        }
    } else {
        None
    };
    Ok(WebInputs { console, args: values, hint, replay })
}

fn flag(prefix: &str, path: &Path) -> OsString {
    let mut arg = OsString::from(prefix);
    arg.push(path);
    arg
}

fn compile(
    sources: &[PathBuf],
    ownership: super::package_scope::Packages,
    project: Option<&super::workspace::Project>,
    kit: &Path,
    backend: &Path,
    work: &Work,
    out: &Path,
    options: &mut WebInputs,
    #[cfg(rv_scanner)] codegen: scanner::rv_WebCodegen,
) -> Result<(Vec<u8>, PathBuf)> {
    let mut libraries = Libraries {
        ownership,
        origins: super::diagnostics::Sources::enabled(),
        complete_types: true,
        compiled_web: true,
        target: Some(super::capabilities::Target::named("web")?),
        ..Default::default()
    };
    let inputs = sources.iter().map(|file| {
        let input = libraries.assets.read_source(file, project)?;
        Ok((file.as_path(), input))
    }).collect::<Result<Vec<_>>>()?;
    let mut items = compile_sources(&inputs, &mut libraries)?;
    libraries.assets.check_output(out)?;
    libraries.assets.append(&mut items, false);
    #[cfg(rv_scanner)]
    let (code, target, standalone) = {
        use scanner::{rv_web_application, rv_web_target, RvList};
        let console = kit.join("components/console");
        let lantern = super::lantern_target(kit, "lantern-web");
        let standalone = rv_web_target(
            libraries.external || !libraries.packages.is_empty(),
            RvList::new(libraries.standard.iter().cloned().collect()),
            RvList::new(MODULES.iter().map(|s| (*s).to_owned()).collect()),
            options.console, libraries.lantern, libraries.game_loop, libraries.canvas,
            options.replay.is_some(),
            |plain| {
                let root = if plain { &console } else { &lantern };
                root.join("lib/librustv_web.rlib").is_file()
            },
        )?;
        let target = if standalone { console } else { lantern };
        (rv_web_application(ENTRY.into(), items), target, standalone)
    };
    #[cfg(not(rv_scanner))]
    let (code, target, standalone) = {
        let mut code = String::from(ENTRY);
        code.push_str("\nmod application {\n#![forbid(unsafe_code)]\nuse rustv_web as rustv_modules;\nuse rustv_web::prelude::*;\n#[cfg(not(rustv_text_web))]\nuse rustv_web::lantern;\n");
        code.push_str(&items);
        code.push_str("\n}\n");
        if libraries.external
            || !libraries.packages.is_empty()
            || libraries
                .standard
                .iter()
                .any(|module| !MODULES.contains(&module.as_str()))
        {
            return Err(format!(
                "web builds support use lantern and these standard modules: {}",
                MODULES.join(", ")
            ));
        }
        options.check(&libraries)?;
        // Inspect resolved imports across all files. Even a text program can
        // depend on a drawing helper that belongs to the Lantern Web target.
        let console = kit.join("components/console");
        let graphics = libraries.lantern
            || ["color", "raster", "sdl"].iter().any(|m| libraries.standard.contains(*m));
        let plain = options.console && !graphics;
        let standalone = plain && console.join("lib/librustv_web.rlib").is_file();
        let target = if standalone {
            console
        } else {
            super::lantern_target(kit, "lantern-web")
        };
        if !target.join("lib/librustv_web.rlib").is_file() {
            return Err(if plain {
                "compiled text programs require the console or Lantern Web target. Run rustv sdk add console in a matching portable kit, or use --playground with the offline manual"
            } else {
                "graphical web builds require the Lantern Web SDK. Run rustv sdk add lantern in a portable release kit, make compiler-lantern-web in a checkout or use --playground with the offline manual"
            }.into());
        }
        (code, target, standalone)
    };
    if let [(_, source)] = inputs.as_slice() {
        options.use_starter_hint(source);
    }
    // The backend parses its arguments as UTF-8, including generated
    // input and remap paths. Keep the final rename beside the user's
    // output and move only the private compiler files when needed.
    let scratch;
    let work = if work.0.to_str().is_some() {
        work
    } else {
        let root = std::env::temp_dir();
        if root.to_str().is_none() {
            return Err("web builds need a UTF-8 temporary directory for the compiler".into());
        }
        scratch = Work::new(&root)?;
        &scratch
    };
    let input = work.0.join("game.rs");
    fs::write(&input, &code).map_err(|e| e.to_string())?;
    let binary = work.0.join("game.wasm");
    let mut command = if backend.is_dir() {
        let mut compiler = bundled_compiler(backend)?;
        compiler.arg(flag("-Clinker=", &backend.join("rustv-linker")));
        compiler
    } else {
        #[cfg(portable_sdk)]
        {
            let root = super::targets::sysroot()?;
            let compiler = root.join("bin").join(format!("rustc{}", std::env::consts::EXE_SUFFIX));
            let linker = super::platform_runtime::lld(&root);
            if !compiler.is_file() || !linker.is_file() {
                return Err("compiled web builds need rustc and rust-lld in the host toolchain".into());
            }
            let mut cmd = Command::new(compiler);
            // The wasm sysroot below contains only target libraries. On
            // macOS rust-lld also needs the compiler's host libLLVM.dylib.
            if cfg!(target_os = "macos") {
                cmd.env("DYLD_LIBRARY_PATH", root.join("lib"));
            }
            cmd.arg(flag("-Clinker=", &linker));
            cmd
        }
        #[cfg(not(portable_sdk))]
        Command::new("rustc")
    };
    libraries.assets.stage(&work.0, &mut command)?;
    #[cfg(rv_scanner)]
    command.args(scanner::rv_web_backend(standalone, options.console, codegen)?.as_slice());
    #[cfg(not(rv_scanner))]
    {
        if standalone {
            command.args(["--cfg", "rustv_text_web"]);
        }
        if options.console {
            command.args(["--cfg", "rustv_console"]);
        }
        command
            .args([
                "--target=wasm32-unknown-unknown",
                "--edition=2021",
                "--crate-name=rustv_game",
                "--crate-type=cdylib",
                "-Aunused",
                "-Anonstandard_style",
                "-Copt-level=s",
                "-Cpanic=abort",
                "-Cstrip=symbols",
                "-Coverflow-checks=yes",
                "-Clink-arg=--max-memory=268435456",
                "-Clink-arg=-zstack-size=4194304",
            ]);
    }
    let sdk = target.join("lib");
    let mut map = work.0.as_os_str().to_owned();
    map.push("=rustv");
    command
        .arg("--sysroot")
        .arg(target.join("sysroot"))
        .arg("-L")
        .arg(&sdk)
        .arg("--extern")
        .arg(flag("rustv_web=", &sdk.join("librustv_web.rlib")))
        .arg("--remap-path-prefix")
        .arg(map)
        .arg(&input)
        .arg("-o")
        .arg(&binary);
    let success = if let Some(origins) = &mut libraries.origins {
        origins.compile(&mut command, &code, Some(&input))?
    } else {
        command.status().map_err(|e| format!("cannot start WebAssembly backend: {e}"))?.success()
    };
    if !success {
        return Err("web build failed. Check the web target's supported calls".into());
    }
    Ok((fs::read(binary).map_err(|e| e.to_string())?, target))
}

pub(super) fn export(mut args: Vec<OsString>) -> Result<Option<Playground>> {
    args.remove(0);
    let program_args = if let Some(pos) = args.iter().position(|s| s == "--") {
        let rest = args.split_off(pos + 1);
        args.pop();
        rest
    } else {
        vec![]
    };
    let out = PathBuf::from(option(&mut args, "-o")?.ok_or(USAGE)?);
    let raw = match out.extension().and_then(OsStr::to_str) {
        Some("wasm") => true,
        Some("html") => false,
        _ => return Err(USAGE.into()),
    };
    let controls = option(&mut args, "--controls")?;
    let replay = option(&mut args, "--replay")?.map(PathBuf::from);
    #[cfg(rv_scanner)]
    let (console, playground, codegen) = {
        let words = args.iter().map(|arg| arg.to_str().unwrap_or("").to_owned()).collect();
        let (console, playground, codegen, files) = scanner::rv_web_sources(
            scanner::RvList::new(words), raw, controls.is_some(), replay.is_some(), !program_args.is_empty(),
        )?;
        args = files.as_slice().iter().map(|&i| args[i as usize].clone()).collect();
        (console, playground, codegen)
    };
    #[cfg(not(rv_scanner))]
    let (console, playground) = {
        let console = if let Some(i) = args.iter().position(|s| s == "--console") {
            args.remove(i);
            if args.iter().any(|s| s == "--console") {
                return Err("duplicate --console".into());
            }
            if controls.is_some() || replay.is_some() {
                return Err("--console cannot be combined with --controls or --replay".into());
            }
            true
        } else {
            false
        };
        let playground = if let Some(i) = args.iter().position(|s| s == "--playground") {
            args.remove(i);
            if args.iter().any(|s| s == "--playground") {
                return Err("duplicate --playground".into());
            }
            if raw {
                return Err("--playground writes a standalone .html file".into());
            }
            true
        } else {
            false
        };
        if raw && (controls.is_some() || replay.is_some() || !program_args.is_empty()) {
            return Err("use HTML output to embed arguments, controls or a replay".into());
        }
        (console, playground)
    };
    if out.symlink_metadata().is_ok_and(|p| !p.is_file()) {
        return Err("web output must be a regular file".into());
    }
    let mut entry = None;
    let mut ownership = super::package_scope::Packages::default();
    let project = super::workspace::resolve(&args)?;
    if let Some(project) = project.as_ref() {
        project.protect(&out)?;
        ownership = project.packages.clone();
        entry = Some(project.entry.clone());
        args = project.files.iter().map(|file| file.as_os_str().to_owned()).collect();
    }
    let mut sources: Vec<_> = args.into_iter().map(PathBuf::from).collect();
    if sources.is_empty() {
        return Err(USAGE.into());
    }
    let entry = entry.or_else(|| sources.iter().find(|p| p.file_name().is_some_and(|s| s == "main.rv")).cloned())
        .unwrap_or_else(|| sources[0].clone());
    sources.sort_by(|a, b| a.file_name().cmp(&b.file_name()).then_with(|| a.cmp(b)));
    for file in &sources {
        check_output(file, &out)?;
        if file.extension().is_none_or(|s| s != "rv") {
            return Err(USAGE.into());
        }
    }
    let sdk = super::driver_path()?;
    if playground {
        let options = options(&program_args, controls, replay, &out, true, console)?;
        return Playground::new(&sdk, sources, ownership, entry, out, options, project).map(Some);
    }
    let kit = sdk.parent().ok_or("missing compiler directory")?;
    let mut extras = options(&program_args, controls, replay, &out, false, console)?;
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staging = Work::new(parent)?;
    let (wasm, target) = compile(
        &sources, ownership, project.as_ref(), kit, &sdk.with_file_name("backend"), &staging, &out, &mut extras,
        #[cfg(rv_scanner)] codegen,
    )?;
    let file = staging.0.join("output");
    let mut result = fs::File::create(&file).map_err(|e| e.to_string())?;
    if raw {
        result.write_all(&wasm)
    } else {
        let page = fs::read_to_string(target.join("player.html"))
            .map_err(|e| format!("cannot load web player: {e}"))?;
        #[cfg(rv_scanner)]
        let page = scanner::rv_web_page(
            page, extras.console, false,
            format!("{{{}}}", extras.fields(false).join(",")),
            || Ok(encode(&wasm)),
        )?;
        #[cfg(not(rv_scanner))]
        let page = {
            if extras.console && !page.contains("id=\"console-app\"") {
                return Err("--console needs an up-to-date web target. Update the SDK or run make compiler-lantern-web.".into());
            }
            if page.matches("@@PROGRAM@@").count() != 1 || page.matches("@@OPTIONS@@").count() != 1 {
                return Err("incomplete web player template".into());
            }
            page
                .replace("@@PROGRAM@@", &encode(&wasm))
                .replace("@@OPTIONS@@", &format!("{{{}}}", extras.fields(false).join(",")))
        };
        result.write_all(page.as_bytes())
    }
    .map_err(|e| e.to_string())?;
    drop(result);
    fs::rename(&file, &out).map_err(|e| format!("cannot write {}: {e}", out.display()))?;
    println!("Built {} ({} WebAssembly bytes)", out.display(), wasm.len());
    Ok(None)
}
