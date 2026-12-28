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

pub(crate) struct Runtime {
    pub prebuilt: bool,
    pub host: bool,
    pub local: bool,
    pub exportable: bool,
}

#[cfg(rv_scanner)]
pub(crate) fn profile(manifest: &str) -> Runtime {
    let flags = super::scanner::rv_sdk_runtime(manifest.into());
    Runtime {
        prebuilt: flags.p_prebuilt, host: flags.p_host,
        local: flags.p_local, exportable: flags.p_exportable,
    }
}

#[cfg(not(rv_scanner))]
pub(crate) fn profile(manifest: &str) -> Runtime {
    let prebuilt = manifest.lines().any(|line| line == "prebuilt-runtime");
    let host = manifest.lines().any(|line| line == "host-toolchain");
    let local = manifest.lines().any(|line| line == "target-std");
    Runtime { prebuilt, host, local, exportable: prebuilt && !host }
}

fn linker(host: bool) -> Result<PathBuf> {
    let root = if host {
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
    use crate::sdk_digest::Sha256;
    linker(profile(manifest).host)?;
    let basename = |name: &str| Path::new(name).file_name() == Some(std::ffi::OsStr::new(name));
    let verify_file = |name: &str, digest: &str| -> Result<()> {
        let path = pack.join("runtime").join(name);
        let mut file = fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut hash = Sha256::new();
        std::io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
        if hash.finish() != digest {
            return Err(format!("runtime digest mismatch for {}", path.display()));
        }
        Ok(())
    };
    #[cfg(rv_scanner)]
    {
        super::scanner::rv_sdk_runtime_inventory(
            target.into(), manifest.into(), |name| basename(&name),
            |name, digest| verify_file(&name, &digest),
        )
    }
    #[cfg(not(rv_scanner))]
    {
        let mut files = std::collections::BTreeSet::new();
        for line in manifest.lines() {
            let Some((digest, name)) = line.split_once("  runtime/") else { continue };
            if !basename(name) || !files.insert(name) {
                return Err(format!("invalid runtime file name {name}"));
            }
            verify_file(name, digest)?;
        }
        if !target.ends_with("-apple-darwin") && files.is_empty() {
            return Err(format!("missing runtime inventory for {target}"));
        }
        Ok(())
    }
}

pub fn configure(backend: &mut Command, pack: &Path, target: &str) -> Result<bool> {
    let manifest = fs::read_to_string(pack.join("sdk.version")).map_err(|e| e.to_string())?;
    let runtime = profile(&manifest);
    if !runtime.prebuilt {
        return Ok(false);
    }
    let linker = linker(runtime.host)?;
    let runtime = pack.join("runtime");
    #[cfg(rv_scanner)]
    {
        let plan = super::scanner::rv_sdk_runtime_link(target.into(), || runtime.is_dir())?;
        if plan.p_search {
            backend.arg("-L").arg(option("native=", &runtime));
        }
        let executable = if plan.p_adapter {
            let adapter = runtime.join(format!("windows-lld{}", env::consts::EXE_SUFFIX));
            require(&adapter)?;
            backend.env("RUSTV_NATIVE_LLD", linker);
            adapter
        } else {
            linker
        };
        for flag in plan.p_options.into_vec() {
            backend.arg("-C").arg(format!("link-arg={flag}"));
        }
        for name in plan.p_files.into_vec() {
            let file = runtime.join(name);
            require(&file)?;
            backend.arg("-C").arg(option("link-arg=", &file));
        }
        backend.arg("-C").arg(option("linker=", &executable));
        backend.arg("-C").arg(format!("linker-flavor={}", plan.p_flavor));
        Ok(true)
    }
    #[cfg(not(rv_scanner))]
    configure_seed(backend, target, linker, runtime)
}

#[cfg(not(rv_scanner))]
fn configure_seed(backend: &mut Command, target: &str, linker: PathBuf, runtime: PathBuf) -> Result<bool> {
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
