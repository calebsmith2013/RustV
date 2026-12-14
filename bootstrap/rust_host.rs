// SPDX-License-Identifier: GPL-3.0-only
//! Compile a trusted Rust crate root with an optional synchronous RustV
//! module. Reuse the portable driver's validation, target jobs and linker.
use super::{
    compile_sources, driver_path, link, read_source, synchronous, targets, Libraries, LinkPlan,
    Result,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) const USAGE: &str = "rustv1 build --rust-host HOST.rs [--sdk-crate NAME ...] [--test] [--deny-warnings] [TARGET OPTIONS] [MODULE.rv ...] -o OUTPUT | rustv1 sdk-crates [--sdk-root DIR]";

#[derive(Default)]
pub(super) struct Config {
    crates: BTreeSet<String>,
    pub tests: bool,
    pub strict: bool,
}

impl Config {
    pub fn requested(&self) -> bool {
        !self.crates.is_empty() || self.tests || self.strict
    }

    pub fn add(&mut self, name: OsString) -> Result<()> {
        let name = name
            .into_string()
            .map_err(|_| "expected an SDK crate name")?;
        if !valid_name(&name) {
            return Err(format!("invalid SDK crate name {name:?}"));
        }
        if !self.crates.insert(name.clone()) {
            return Err(format!("duplicate SDK crate {name}"));
        }
        Ok(())
    }

    // Keep the host source as rustc's real crate root. Its relative mod,
    // include! and include_bytes! paths and crate-level attributes still work.
    pub fn link(
        &self,
        mut rustc: Command,
        host: &Path,
        lib: &Path,
        module: &str,
        staged: &Path,
    ) -> Result<()> {
        rustc.args([
            "--edition=2024",
            "--crate-name",
            "rustv_host",
            "--cfg",
            "rustv_host",
        ]);
        if self.tests {
            rustc.arg("--test");
        }
        if self.strict {
            rustc.arg("-Dwarnings");
        }
        let deps = lib.join("stdlib-deps");
        let mut search = OsString::from("dependency=");
        search.push(&deps);
        rustc.arg("-L").arg(search);
        if !self.crates.is_empty() {
            let index = catalog(&deps)?;
            for name in &self.crates {
                let path = match index.get(name) {
                    Some(Some(path)) => path,
                    Some(None) => {
                        return Err(format!("ambiguous SDK crate {name} in {}", deps.display()))
                    }
                    None => {
                        return Err(format!(
                            "no precompiled SDK crate {name} in {}",
                            deps.display()
                        ))
                    }
                };
                let mut arg = OsString::from(format!("{name}="));
                arg.push(path);
                rustc.arg("--extern").arg(arg);
            }
        }
        rustc.env_remove("RUSTV_MODULE");
        if !module.is_empty() {
            // Job::stage creates a private directory per target, removed
            // after all links (including the generated modules) have closed.
            let mut file = staged.with_file_name("rustv-module.rs");
            if file == staged {
                file.set_file_name("rustv-host-module.rs");
            }
            fs::write(&file, module).map_err(|e| format!("{}: {e}", file.display()))?;
            rustc.env("RUSTV_MODULE", file);
        }
        let status = rustc
            .arg(host)
            .arg("-o")
            .arg(staged)
            .status()
            .map_err(|e| format!("cannot run Rust host compiler: {e}"))?;
        if !status.success() {
            return Err(format!("Rust host compiler failed ({status})"));
        }
        Ok(())
    }
}

fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

// Cargo can build different feature sets for one crate. Keep an explicit
// ambiguity marker so neither the inventory nor linking chooses by order.
pub(super) fn catalog(directory: &Path) -> Result<BTreeMap<String, Option<PathBuf>>> {
    let mut entries = BTreeMap::new();
    for entry in fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))? {
        let file = entry.map_err(|e| e.to_string())?.path();
        let Some((name, hash)) = file
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("lib"))
            .and_then(|s| s.strip_suffix(".rlib"))
            .and_then(|s| s.rsplit_once('-'))
        else {
            continue;
        };
        if valid_name(name)
            && !hash.is_empty()
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && file.is_file()
        {
            entries
                .entry(name.to_owned())
                .and_modify(|e| *e = None)
                .or_insert(Some(file));
        }
    }
    Ok(entries)
}

pub(super) fn build(options: &targets::Options, host: &Path, mut args: &[OsString]) -> Result<()> {
    if !host.is_file() || host.extension().is_none_or(|s| s != "rs") {
        return Err(format!("expected a Rust host file ending in .rs\n{USAGE}"));
    }
    let host = std::path::absolute(host).map_err(|e| e.to_string())?;
    let mut optimize = false;
    let mut sdk_only = false;
    while let Some(flag) = args.first() {
        match flag.to_str() {
            Some("-O" | "--optimize") if !optimize => optimize = true,
            Some("--sdk-only") if !sdk_only => sdk_only = true,
            _ => break,
        }
        args = &args[1..];
    }
    if args.len() < 2 || args[args.len() - 2] != "-o" {
        return Err(USAGE.into());
    }
    let output = Path::new(&args[args.len() - 1]);
    let inputs = &args[..args.len() - 2];
    let mut sources = Vec::with_capacity(inputs.len() + 1);
    for file in inputs.iter().map(Path::new) {
        if file.extension().is_none_or(|s| s != "rv") {
            return Err(format!("expected a synchronous .rv module\n{USAGE}"));
        }
        sources.push((file, read_source(file, false)?));
    }
    sources.sort_by(|(a, _), (b, _)| a.file_name().cmp(&b.file_name()).then(a.cmp(b)));
    let mut libraries = Libraries {
        sdk_only: true,
        synchronous: true,
        ..Default::default()
    };
    let module = if sources.is_empty() {
        String::new()
    } else {
        let mut items = compile_sources(&sources, &mut libraries)?;
        libraries.assets.append(&mut items, true);
        synchronous::module(&items, &libraries, false)?
    };
    // Include the Rust entry in the output alias checks. Host builds never
    // reuse links since rustc may read additional files and environment.
    sources.push((&host, String::new()));
    let plan = LinkPlan {
        rust_host: Some(&options.host_config),
        input: &host,
        code: &module,
        libraries: &libraries,
        partition: !inputs.is_empty(),
        checking: false,
        optimize,
        native: false,
        host: true,
        host_tests: options.host_config.tests,
        shared: false,
        with_engine: false,
        check_visual: false,
    };
    let driver = driver_path()?;
    let lib = driver.parent().ok_or("missing compiler directory")?;
    options.build(lib, output, &sources, &plan, |library, target, staged| {
        link(&plan, library, staged, target)
    })
}
