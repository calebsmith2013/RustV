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

fn linker(manifest: &str) -> Result<PathBuf> {
    let root = if manifest.lines().any(|line| line == "host-toolchain") {
        super::targets::sysroot()?
    } else {
        super::driver_path()?
            .with_file_name("toolchain")
            .join("rust")
    };
    let path = lld(&root);
    require(&path)?;
    Ok(path)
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

/// A full runtime digest check belongs in doctor, outside the link hot path.
pub fn verify(pack: &Path, target: &str, manifest: &str) -> Result<()> {
    use sha2::{Digest, Sha256};
    linker(manifest)?;
    let mut files = std::collections::BTreeSet::new();
    for line in manifest.lines() {
        let Some((digest, name)) = line.split_once("  runtime/") else {
            continue;
        };
        if Path::new(name).file_name() != Some(std::ffi::OsStr::new(name)) || !files.insert(name) {
            return Err(format!("invalid runtime file name {name}"));
        }
        let path = pack.join("runtime").join(name);
        let mut file = fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut hash = Sha256::new();
        std::io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
        if format!("{:x}", hash.finalize()) != digest {
            return Err(format!("runtime digest mismatch for {}", path.display()));
        }
    }
    if !target.ends_with("-apple-darwin") && files.is_empty() {
        return Err(format!("missing runtime inventory for {target}"));
    }
    Ok(())
}

pub fn configure(backend: &mut Command, pack: &Path, target: &str) -> Result<bool> {
    let manifest = fs::read_to_string(pack.join("sdk.version")).map_err(|e| e.to_string())?;
    if !manifest.lines().any(|line| line == "prebuilt-runtime") {
        return Ok(false);
    }
    let linker = linker(&manifest)?;
    let runtime = pack.join("runtime");
    let darwin = target.ends_with("-apple-darwin");
    if !darwin && !runtime.is_dir() {
        return Err(format!("missing platform runtime for {target}"));
    }
    let mut executable = linker.clone();
    if !darwin {
        backend.arg("-L").arg(option("native=", &runtime));
    }
    match target {
        "x86_64-unknown-linux-gnu" | "aarch64-unknown-linux-gnu" => {
            let loader = if target.starts_with("x86_64-") {
                "/lib64/ld-linux-x86-64.so.2"
            } else {
                // rustc adds this workaround for GNU cc, but we use LLD directly.
                backend.args(["-C", "link-arg=--fix-cortex-a53-843419"]);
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
            // LLD otherwise embeds the current time on every relink, even
            // when a Rust host's checked sources and object files match.
            backend.args(["-C", "link-arg=--no-insert-timestamp"]);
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
