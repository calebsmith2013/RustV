// SPDX-License-Identifier: GPL-3.0-only
//! Compile a trusted Rust crate root with an optional synchronous RustV
//! module. Reuse the portable driver's validation, target jobs and linker.
use super::{
    compile_sources, driver_path, link, read_source, synchronous, targets, Libraries, LinkPlan,
    Result,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

pub(super) const USAGE: &str = "rustv1 build --rust-host HOST.rs [--sdk-crate NAME ...] [--test] [--deny-warnings] [TARGET OPTIONS] [MODULE.rv ...] -o OUTPUT | rustv1 sdk-crates [--sdk-root DIR]";

// include!(env!("RUSTV_MODULE")) tracks the path as well as the contents.
// Reuse the name, never the contents. A busy or stale name belongs to
// someone else, so that build can still use the normal private stage.
struct ModuleFile(PathBuf);

impl ModuleFile {
    fn claim(dir: &Path, module: &str) -> Result<Option<Self>> {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = std::path::absolute(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .join("rustv-module.rs");
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let owned = Self(path);
        let result = file.write_all(module.as_bytes());
        drop(file);
        result.map_err(|e| format!("{}: {e}", owned.0.display()))?;
        Ok(Some(owned))
    }
}

impl Drop for ModuleFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Clone, Default)]
pub(super) struct Config {
    crates: BTreeSet<String>,
    pub tests: bool,
    pub strict: bool,
}

impl Config {
    pub fn crates(&self) -> &BTreeSet<String> {
        &self.crates
    }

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
}

impl targets::Options {
    // Keep the host source as rustc's real crate root. Its relative mod,
    // include! and include_bytes! paths and crate-level attributes still work.
    pub fn link_rust_host(
        &self,
        mut rustc: Command,
        host: &Path,
        lib: &Path,
        target: &str,
        module: &str,
        staged: &Path,
    ) -> Result<()> {
        let config = &self.host_config;
        rustc.args([
            "--edition=2024",
            "--crate-name",
            "rustv_host",
            "--cfg",
            "rustv_host",
        ]);
        if config.tests {
            rustc.arg("--test");
        }
        if config.strict {
            rustc.arg("-Dwarnings");
        }
        // Every host uses the rustv_host crate name. Separate source roots
        // and test builds so unrelated programs can share a parent cache.
        // rustc still sees the live files and performs every final link.
        let mut incremental = None;
        if let Some(root) = &self.incremental {
            let mut hash = Sha256::new();
            hash.update([u8::from(config.tests)]);
            hash.update(host.as_os_str().as_encoded_bytes());
            let slot = format!("{:x}", hash.finalize());
            let dir = root.join(target).join("rust-host").join(&slot[..24]);
            let mut option = OsString::from("incremental=");
            option.push(&dir);
            // Avoid spawning hundreds of tiny codegen units for each
            // target when the driver is already linking in parallel.
            rustc.arg("-C").arg(option).arg("-Ccodegen-units=8");
            incremental = Some(dir);
        }
        let deps = lib.join("stdlib-deps");
        let mut search = OsString::from("dependency=");
        search.push(&deps);
        rustc.arg("-L").arg(search);
        if !config.crates.is_empty() {
            let index = catalog(&deps)?;
            for name in &config.crates {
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
        let owned = match incremental {
            Some(dir) if !module.is_empty() => ModuleFile::claim(&dir, module)?,
            _ => None,
        };
        if let Some(file) = &owned {
            rustc.env("RUSTV_MODULE", &file.0);
        } else if !module.is_empty() {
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
        portable: options,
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
