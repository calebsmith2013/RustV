// SPDX-License-Identifier: GPL-3.0-only
//! Inspect and use the SDK beside this compiler, including a relocated kit.
use super::{driver_path, json, launch, Result};
use std::env;
use std::ffi::OsString;
#[cfg(not(rv_scanner))]
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) fn site(driver: &Path) -> PathBuf {
    env::var_os("RUSTV_DOCS")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| driver.with_file_name("site"))
}

// Read the packaged data as JSON only. The editor and exercise command
// share this catalog even when the SDK has moved to another directory.
pub(super) fn manual() -> Result<json::Value> {
    let file = site(&driver_path()?).join("compiled/manual.js");
    let text = fs::read_to_string(&file).map_err(|e| {
        format!(
            "cannot read {}: {e}. Run make docs or set RUSTV_DOCS to the matching offline manual.",
            file.display()
        )
    })?;
    let (_, data) = text.split_once(" = ").ok_or("invalid manual")?;
    json::parse(data.trim().trim_end_matches(';').as_bytes())
}

pub(super) fn open(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    let mut app = {
        let mut app = Command::new("rundll32.exe");
        app.arg("url.dll,FileProtocolHandler");
        app
    };
    #[cfg(target_os = "macos")]
    let mut app = Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut app = Command::new("xdg-open");
    let status = app
        .arg(url)
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("cannot open a browser ({e}). Open {url} manually."))?;
    if !status.success() {
        return Err(format!("cannot launch the browser. Open {url} manually."));
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
fn escape(s: &str, path: bool) -> String {
    let mut encoded = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) || path && b"/:".contains(&b) {
            encoded.push(b as char);
        } else {
            write!(encoded, "%{b:02X}").unwrap();
        }
    }
    encoded
}

pub(super) fn file_url(path: &Path) -> Result<String> {
    let real = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = real.to_str().ok_or("the browser needs a UTF-8 filename")?;
    #[cfg(rv_scanner)]
    { Ok(super::scanner::rv_manual_file(text.to_owned(), cfg!(windows))) }
    #[cfg(not(rv_scanner))]
    {
        #[cfg(windows)]
        let text = {
            let raw = text.strip_prefix(r"\\?\").unwrap_or(text);
            if let Some(server) = raw.strip_prefix(r"UNC\") {
                format!("//{}", server.replace('\\', "/"))
            } else {
                format!("/{}", raw.replace('\\', "/"))
            }
        };
        #[cfg(windows)]
        let text = text.as_str();
        let scheme = if text.starts_with("//") {
            "file:"
        } else {
            "file://"
        };
        Ok(format!("{scheme}{}", escape(text, true)))
    }
}

// Use the Studio shipped with this SDK, including after relocation.
pub(super) fn ide(args: &[OsString]) -> Result<()> {
    let program = driver_path()?.with_file_name(format!("rustv-ide{}", env::consts::EXE_SUFFIX));
    if !program.is_file() {
        return Err("RustV Studio is included in the Linux developer kit. From source, run make ide and use build/lantern-developer/rustv ide.".into());
    }
    let status = Command::new(&program)
        .args(args)
        .status()
        .map_err(|e| format!("cannot launch {}: {e}", program.display()))?;
    std::process::exit(status.code().unwrap_or(1));
}

pub(super) fn docs(args: &[OsString]) -> Result<()> {
    const USAGE: &str = "usage: rustv docs [--print] [QUERY | --api CALL | --play LESSON | --guide CHAPTER | --gallery]";
    #[cfg(rv_scanner)]
    let Some((print, route)) = super::scanner::rv_manual_route(args.len() as u64, |i| {
        args[i as usize].to_str().map(str::to_owned)
    }).map_err(|_| USAGE)? else {
        println!("{USAGE}");
        return Ok(());
    };
    #[cfg(not(rv_scanner))]
    let (print, route) = {
        let mut rest = vec![];
        let mut print = false;
        for arg in args {
            match arg.to_str().ok_or(USAGE)? {
                "--print" if !print => print = true,
                "--help" | "-h" => {
                    println!("{USAGE}");
                    return Ok(());
                }
                arg => rest.push(arg),
            }
        }
        let route = match rest.as_slice() {
            [] => String::new(),
            ["--gallery"] => "#gallery".into(),
            ["--api"] => "#api".into(),
            ["--play"] => "#play/hello".into(),
            [flag @ ("--api" | "--play" | "--guide"), name]
                if !name.is_empty()
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) =>
            {
                format!("#{}/{}", &flag[2..], name)
            }
            words if words.iter().all(|w| !w.starts_with('-')) => {
                format!("#api?q={}", escape(&words.join(" "), false))
            }
            _ => return Err(USAGE.into()),
        };
        (print, route)
    };
    let index = site(&driver_path()?).join("index.html");
    if !index.is_file() {
        return Err(format!(
            "no manual at {}. Run make docs or set RUSTV_DOCS to the extracted manual.",
            index.display()
        ));
    }
    let url = format!("{}{route}", file_url(&index)?);
    println!("{url}");
    if print {
        Ok(())
    } else {
        open(&url)
    }
}

pub(super) fn doctor(args: &[OsString]) -> Result<()> {
    #[cfg(rv_scanner)]
    let quick = super::scanner::rv_doctor_quick(args.len() as u64,
        args.first().and_then(|a| a.to_str()).unwrap_or_default().to_owned())?;
    #[cfg(not(rv_scanner))]
    let quick = match args {
        [] => false,
        [arg] if arg == "--quick" => true,
        _ => return Err("usage: rustv doctor [--quick]".into()),
    };
    let driver = driver_path()?;
    let kit = driver.parent().ok_or("cannot find the SDK")?;
    let version = include_str!("../VERSION").trim();
    println!(
        "RustV {version} on {} {}\nSDK {}",
        env::consts::OS,
        env::consts::ARCH,
        kit.display()
    );
    #[cfg(portable_sdk)]
    let packs = super::targets::installed(kit).map_err(|e| format!("SDK checks failed. {e}"))?;
    #[cfg(not(portable_sdk))]
    let packs = vec![(String::new(), kit.to_owned())];
    let tools = kit.join("toolchain/rust/bin");
    #[cfg(rv_scanner)]
    {
        use super::scanner::{rv_DoctorSettings, rv_doctor_review};
        let manual = site(&driver);
        let suffix = env::consts::EXE_SUFFIX;
        let settings = rv_DoctorSettings(quick, cfg!(portable_sdk),
            option_env!("RUSTV_PORTABLE_HOST").unwrap_or_default().into(),
            version.into(), suffix.into());
        rv_doctor_review(
            settings, packs.len() as u64,
            |i| packs[i as usize].0.clone(),
            |i, file| packs[i as usize].1.join(file).is_file(),
            |i| fs::read_to_string(packs[i as usize].1.join("sdk.version")).unwrap_or_default(),
            #[cfg(portable_sdk)]
            |i, manifest| {
                let (target, root) = &packs[i as usize];
                super::platform_runtime::verify(root, target, &manifest)
            },
            #[cfg(not(portable_sdk))]
            |_, _| unreachable!(),
            |file| kit.join(file).is_file(),
            || tools.is_dir(),
            || tools.join(format!("cargo{suffix}")).exists(),
            || kit.join("backend").is_dir(),
            |tool| tool_version(&tools, &tool),
            || {
                if !manual.join("index.html").is_file() { return None; }
                let raw = fs::read(manual.join("compiled/playground.json")).ok()?;
                json::parse(&raw).ok()
            },
            |component, file| super::lantern_target(kit, &component).join(file).is_file(),
            |source, local| doctor_build(&driver, &packs, &source, local),
            |good, line| if good { println!("  {line}"); } else { eprintln!("  {line}"); },
        )
    }
    #[cfg(not(rv_scanner))]
    doctor_seed(&driver, kit, &tools, &packs, version, quick)
}

#[cfg(not(rv_scanner))]
fn doctor_seed(driver: &Path, kit: &Path, tools: &Path, packs: &[(String, PathBuf)],
               version: &str, quick: bool) -> Result<()> {
    let suffix = env::consts::EXE_SUFFIX;
    let mut problems = 0;
    let mut check = |ok: bool, name: &str| {
        if ok {
            println!("  ok  {name}");
        } else {
            eprintln!("  missing or incompatible  {name}");
            problems += 1;
        }
    };
    let (prebuilt, headless) = {
        let mut prebuilt = false;
        let mut headless = false;
        for (target, root) in packs {
            if !target.is_empty() {
                println!("  target: {target}");
            }
            for file in ["sdk.version", "librustv_std.rlib", "librustv_modules.rlib"] {
                check(root.join(file).is_file(), file);
            }
            let manifest = fs::read_to_string(root.join("sdk.version")).unwrap_or_default();
            if cfg!(portable_sdk) && manifest.lines().any(|line| line == "headless") {
                headless = true;
                println!("  headless  QR, raster, SDL and Lantern omitted");
            } else {
                let core = "librustv_lantern.rlib";
                check(root.join(core).is_file(), core);
                // Core kits use separate interfaces for checking a game and running its tests.
                if cfg!(portable_sdk) || !root.join("lantern-engine/librustv_visual.rlib").is_file() {
                    for file in ["librustv_visual_check.rmeta", "librustv_visual_check.rlib"] {
                        check(root.join(file).is_file(), file);
                    }
                }
            }
            if manifest.lines().any(|line| line == "prebuilt-runtime") {
                prebuilt |= !manifest.lines().any(|line| line == "host-toolchain");
                #[cfg(portable_sdk)]
                match super::platform_runtime::verify(root, target, &manifest) {
                    Ok(()) => check(true, "prebuilt runtime and LLD"),
                    Err(reason) => check(false, &format!("{target} runtime ({reason})")),
                }
            }
        }
        (prebuilt, headless)
    };
    check(
        kit.join(format!("rustv-import{suffix}")).is_file(),
        "RustV.toml reader",
    );
    let identity = fs::read_to_string(packs[0].1.join("sdk.version")).unwrap_or_default();
    {
        if let Some(host) = identity.lines().find(|s| s.starts_with("host: ")) {
            println!("  {host}");
        }
        if tools.is_dir() || prebuilt {
            for tool in ["rustc", "cargo"] {
                if prebuilt && tool == "cargo" && !tools.join(format!("cargo{suffix}")).exists() {
                    println!("  optional  Cargo omitted from the prebuilt runtime kit");
                    continue;
                }
                let value = tool_version(&tools, tool);
                let good = value.as_ref().is_some_and(|s| {
                    s.starts_with(tool)
                        && (tool != "rustc" || identity.lines().next() == Some(s.as_str()))
                });
                check(
                    good,
                    &format!("bundled {}", value.as_deref().unwrap_or(tool)),
                );
            }
        } else if kit.join("backend").is_dir() {
            println!("  packaged Linux backend");
        } else {
            println!("  using the host Rust toolchain");
        }
    }
    let manual = site(driver);
    let matching = fs::read(manual.join("compiled/playground.json"))
        .ok()
        .and_then(|raw| json::parse(&raw).ok())
        .is_some_and(|m| m.field("version").and_then(|s| s.text()).ok() == Some(version));
    {
        if matching && manual.join("index.html").is_file() {
            println!("  ok  offline manual and browser player");
        } else {
            println!("  optional  matching manual missing. Run make docs or set RUSTV_DOCS.");
        }
        if headless {
            println!("  No Lantern in headless packs.");
        } else if super::lantern_target(kit, "lantern-engine").join("librustv_visual.rlib").is_file() {
            println!("  ok  Lantern native windows");
        } else {
            println!("  Lantern core. Use rustv web --playground for the browser. Native windows need an engine build.");
        }
        if super::lantern_target(kit, "lantern-web").join("lib/librustv_web.rlib").is_file() {
            println!("  ok  Lantern compiled WebAssembly");
        } else if kit.join("components/lantern.sha256").is_file() {
            println!("  optional  Add native and compiled web targets with rustv sdk add lantern");
        }
        if kit.join("components/console/lib/librustv_web.rlib").is_file() {
            println!("  ok  console WebAssembly");
        } else if kit.join("components/console.sha256").is_file() {
            println!("  optional  Compile text programs for the web with rustv sdk add console");
        }
        if kit.join("components/http/librustv_http.rlib").is_file() {
            println!("  ok  HTTP and HTTPS client");
        } else if kit.join("components/http.sha256").is_file() {
            println!("  optional  Add the HTTP client with rustv sdk add http");
        }
    }
    if !quick {
        #[cfg(portable_sdk)]
        let local = packs.iter().position(|(target, _)| target == env!("RUSTV_PORTABLE_HOST")).map(|i| i as u64);
        #[cfg(not(portable_sdk))]
        let local = Some(0);
        let (linked, output) = doctor_build(driver, packs,
            "use std text;\nfn main() { print(text.ascii_lower(\"RustV\")); }\n", local)?;
        if local.is_some() {
            check(linked && output.as_deref() == Some("rustv\n"), "compile, link and run a program");
        } else {
            check(linked, "compile and link all targets (no host target)");
        }
    }
    if problems > 0 {
        return Err(format!("{problems} SDK checks failed. Reinstall the matching SDK or rebuild with make compiler."));
    }
    Ok(())
}

fn tool_version(tools: &Path, tool: &str) -> Option<String> {
    Command::new(tools.join(format!("{tool}{}", env::consts::EXE_SUFFIX)))
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

// Keep native paths opaque. Return stdout only for a successful executable.
fn doctor_build(driver: &Path, packs: &[(String, PathBuf)], source: &str, local: Option<u64>)
        -> Result<(bool, Option<String>)> {
    let suffix = env::consts::EXE_SUFFIX;
    let scratch = launch::Work::new(&env::temp_dir())?;
    let file = scratch.0.join("doctor.rv");
    fs::write(&file, source).map_err(|e| e.to_string())?;
    let mut build = Command::new(driver);
    build.current_dir(&scratch.0).arg("build").env_remove("RUSTV_TARGET_DIR");
    #[cfg(portable_sdk)]
    let app = {
        let out = scratch.0.join("output");
        build.args(["--all-targets", "--out-dir"]).arg(&out).arg(&file).args(["-o", "doctor"]);
        local.map(|i| out.join(&packs[i as usize].0).join(format!("doctor{suffix}")))
    };
    #[cfg(not(portable_sdk))]
    let app = {
        let _ = (packs, local);
        let path = scratch.0.join(format!("doctor{suffix}"));
        build.arg(&file).arg("-o").arg(&path);
        Some(path)
    };
    let linked = build.status().map_err(|e| format!("cannot run the compiler: {e}"))?.success();
    let output = app.filter(|_| linked).and_then(|app| {
        let run = Command::new(app).current_dir(&scratch.0).output().ok()?;
        if !run.status.success() { return None; }
        String::from_utf8(run.stdout).ok()
    });
    Ok((linked, output))
}
