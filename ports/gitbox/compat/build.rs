// SPDX-License-Identifier: GPL-3.0-only
#[path = "src/digests.rs"]
mod digests;
use digests::rustv as hashes;
use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    for name in [
        "RUSTV",
        "RUSTV_SDK",
        "RUSTV_RUNTIME_SDK",
        "GITBOX_RUSTV_SOURCE",
        "GITBOX_RUSTV_BIN",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let worker = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("gitbox-worker");
    if let Some(prebuilt) = env::var_os("GITBOX_RUSTV_BIN") {
        let path = fs::canonicalize(prebuilt).expect("resolve GITBOX_RUSTV_BIN");
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, &worker).expect("copy RustV Gitbox worker");
    } else {
        assert_eq!(
            env::var("HOST").unwrap(),
            env::var("TARGET").unwrap(),
            "cross-building this adapter requires a target-native GITBOX_RUSTV_BIN"
        );
        let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
        let source = env::var_os("GITBOX_RUSTV_SOURCE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if manifest.join("src/rustv/main.rv").is_file() {
                    manifest.join("src/rustv")
                } else if manifest.join("main.rv").is_file() {
                    manifest.clone()
                } else {
                    manifest.parent().unwrap().to_owned()
                }
            });
        // Cargo must also notice modules added after the worker was built.
        println!("cargo:rerun-if-changed={}", source.display());
        let mut sources: Vec<_> = fs::read_dir(&source)
            .expect("read Gitbox RustV sources")
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|v| v == "rv"))
            .collect();
        sources.sort();
        assert!(
            !sources.is_empty(),
            "no RustV sources in {}",
            source.display()
        );
        for item in &sources {
            println!("cargo:rerun-if-changed={}", item.display());
        }
        if let Some(sdk) = env::var_os("RUSTV_SDK") {
            println!(
                "cargo:rerun-if-changed={}",
                Path::new(&sdk).join("sdk.version").display()
            );
        }
        let compiler = env::var_os("RUSTV")
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("RUSTV_SDK")
                    .map(|p| Path::new(&p).join("rustv1"))
                    .filter(|p| p.is_file())
            })
            .unwrap_or_else(|| "rustv1".into());
        if compiler.is_file() {
            println!("cargo:rerun-if-changed={}", compiler.display());
        }
        let status = Command::new(&compiler)
            .arg("build")
            .args(sources)
            .arg("-o")
            .arg(&worker)
            .status()
            .expect("start RustV compiler (set RUSTV or RUSTV_SDK)");
        assert!(status.success(), "RustV failed to build Gitbox");
    }
    let digest = worker_digest(&worker).expect("hash RustV Gitbox worker");
    println!("cargo:rustc-env=GITBOX_WORKER_SHA256={digest}");
}

fn worker_digest(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut digest = hashes::rv__sha256_start();
    let mut buffer = [0; 65536];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Ok(hashes::rv__sha256_hex(digest)),
            Ok(n) => {
                digest = hashes::rv__sha256_feed(digest, n as u64, |i| buffer[i as usize].into());
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}
