// SPDX-License-Identifier: GPL-3.0-only
//! Link using rust-lld from the host toolchain and target-specific runtime
//! inputs prepared with the SDK. Neither Zig nor a C compiler runs here.
use super::Result;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn lld(root: &Path) -> PathBuf {
    root.join("lib/rustlib")
        .join(env!("RUSTV_PORTABLE_HOST"))
        .join("bin")
        .join(format!("rust-lld{}", env::consts::EXE_SUFFIX))
}

fn require(path: &Path) -> Result<()> {
    if path.is_file() {
        return Ok(());
    }
    Err(format!("missing prebuilt runtime file {}", path.display()))
}

fn option(prefix: &str, path: &Path) -> OsString {
    let mut value = OsString::from(prefix);
    value.push(path);
    value
}

pub fn configure(backend: &mut Command, pack: &Path, target: &str) -> Result<bool> {
    let manifest = fs::read_to_string(pack.join("sdk.version")).map_err(|e| e.to_string())?;
    if !manifest.lines().any(|line| line == "prebuilt-runtime") {
        return Ok(false);
    }
    let rust = env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("toolchain")
        .join("rust");
    let linker = lld(&rust);
    require(&linker)?;
    let runtime = pack.join("runtime");
    if !runtime.is_dir() {
        return Err(format!("missing platform runtime for {target}"));
    }
    let darwin = target.ends_with("-apple-darwin");
    let mut executable = linker.clone();
    if !darwin {
        backend.arg("-L").arg(option("native=", &runtime));
    }
    match target {
        "x86_64-unknown-linux-gnu" | "aarch64-unknown-linux-gnu" => {
            let loader = if target.starts_with("x86_64-") {
                "/lib64/ld-linux-x86-64.so.2"
            } else {
                "/lib/ld-linux-aarch64.so.1"
            };
            backend
                .arg("-C")
                .arg(format!("link-arg=--dynamic-linker={loader}"));
            backend.args(["-C", "link-arg=--allow-shlib-undefined"]);
            for name in ["Scrt1.o", "libc_nonshared.a", "libcompiler_rt.a"] {
                let file = runtime.join(name);
                require(&file)?;
                backend.arg("-C").arg(option("link-arg=", &file));
            }
        }
        "x86_64-pc-windows-gnu" => {
            executable = runtime.join(format!("windows-lld{}", env::consts::EXE_SUFFIX));
            require(&executable)?;
            backend.env("RUSTV_NATIVE_LLD", linker);
        }
        "x86_64-apple-darwin" | "aarch64-apple-darwin" => {}
        _ => return Err(format!("unsupported prebuilt target {target}")),
    }
    backend.arg("-C").arg(option("linker=", &executable));
    backend.arg("-C").arg(if darwin {
        "linker-flavor=ld64.lld"
    } else {
        "linker-flavor=ld.lld"
    });
    Ok(true)
}
