// SPDX-License-Identifier: GPL-3.0-only
//! Installed as <rust-target>-cc, -ar or -ranlib. rustc and cc-rs
//! need an executable path, including on hosts without a Unix shell.
#![forbid(unsafe_code)]

use std::env;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn macos_sdk() -> Result<PathBuf, String> {
    let sdk = env::var_os("SDKROOT").map(PathBuf::from).or_else(|| {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let result = Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
            .ok()?;
        result
            .status
            .success()
            .then(|| PathBuf::from(String::from_utf8_lossy(&result.stdout).trim()))
    });
    sdk.filter(|p| p.is_absolute() && p.join("usr/lib/libSystem.tbd").is_file())
        .ok_or_else(|| "set SDKROOT to an installed macOS SDK for Darwin targets".into())
}

fn triple(target: &str) -> Option<&'static str> {
    Some(match target {
        "x86_64-unknown-linux-gnu" => "x86_64-linux-gnu",
        "aarch64-unknown-linux-gnu" => "aarch64-linux-gnu",
        "x86_64-unknown-linux-musl" => "x86_64-linux-musl",
        "aarch64-unknown-linux-musl" => "aarch64-linux-musl",
        "x86_64-pc-windows-gnu" => "x86_64-windows-gnu",
        "aarch64-apple-darwin" => "aarch64-macos",
        "x86_64-apple-darwin" => "x86_64-macos",
        _ => return None,
    })
}

fn run() -> Result<ExitCode, String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    // Cargo builds some target crates as both rlibs and shared objects.
    // rustc detects this setup-only adapter by its rust-lld filename and
    // supplies GNU LLD arguments, including its export version script.
    if exe.file_stem().and_then(|s| s.to_str()) == Some("rust-lld") {
        let linker = env::var_os("RUSTV_SETUP_LLD").ok_or("missing setup linker")?;
        let runtime = env::var_os("RUSTV_SETUP_LIBS").ok_or("missing setup runtime")?;
        let status = Command::new(linker)
            .args(env::args_os().skip(1))
            .arg("--fix-cortex-a53-843419")
            .arg("-L")
            .arg(runtime)
            .status()
            .map_err(|e| format!("cannot run the ARM64 setup linker: {e}"))?;
        return Ok(if status.success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    let (target, tool) = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.rsplit_once('-'))
        .ok_or("expected a TARGET-cc, TARGET-ar or TARGET-ranlib tool name")?;
    let zig_target = triple(target).ok_or_else(|| format!("unsupported Zig target {target}"))?;
    let mut command = Command::new(env::var_os("ZIG").unwrap_or_else(|| "zig".into()));
    let args = env::args_os().skip(1);
    match tool {
        "ar" | "ranlib" => {
            // Both tools infer the archive format from the object files.
            // A host ranlib can rewrite a foreign index in its own format.
            command.arg(tool).args(args);
        }
        "cc" => {
            command.args(["cc", "-target", zig_target]);
            // cc-rs may pass a Clang triple with a different OS spelling.
            // The installed adapter already selects the target for Zig.
            let args: Vec<_> = args.collect();
            if target.ends_with("-apple-darwin") {
                let sdk = macos_sdk()?;
                command.arg("-isysroot").arg(&sdk);
                if !args.iter().any(|a| a == "-c" || a == "-E") {
                    command.arg("-L").arg(sdk.join("usr/lib"));
                    command.arg("-F").arg(sdk.join("System/Library/Frameworks"));
                }
            }
            for arg in &args {
                if arg.to_str().is_some_and(|s| s.starts_with("--target=")) {
                    continue;
                }
                if target.ends_with("-windows-gnu") {
                    // rustc sends the export definition for a cdylib through
                    // -Wl, but Zig accepts it only as a direct linker input.
                    if let Some(file) = arg
                        .to_str()
                        .and_then(|s| s.strip_prefix("-Wl,"))
                        .filter(|s| s.ends_with(".def") && !s.contains(','))
                    {
                        command.arg(file);
                        continue;
                    }
                    // Zig resolves -l as a DLL reference, while windows-targets
                    // ships versioned MinGW import archives in rustc's -L paths.
                    if let Some(version) = arg
                        .to_str()
                        .and_then(|arg| arg.strip_prefix("-lwindows."))
                        .filter(|v| v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
                    {
                        let library = format!("libwindows.{version}.a");
                        let path = args
                            .windows(2)
                            .filter(|pair| pair[0] == "-L")
                            .map(|pair| std::path::Path::new(&pair[1]).join(&library))
                            .find(|p| p.is_file())
                            .ok_or_else(|| format!("missing {library}"))?;
                        command.arg(path);
                        continue;
                    }
                    // Link the CRT and unwind implementation provided by Zig.
                    if arg == "-lmsvcrt" {
                        command.arg("-lc");
                        continue;
                    }
                    if arg == "-lgcc_eh" {
                        command.arg("-lunwind");
                        continue;
                    }
                    if matches!(
                        arg.to_str(),
                        Some("-lgcc" | "-lmingw32" | "-lmingwex" | "-l:libpthread.a")
                    ) {
                        continue;
                    }
                }
                command.arg(arg);
            }
        }
        _ => return Err(format!("unsupported Zig tool {tool}")),
    }
    let status = command
        .status()
        .map_err(|e| format!("cannot run Zig: {e}"))?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("rustv zig: {e}");
        ExitCode::FAILURE
    })
}
