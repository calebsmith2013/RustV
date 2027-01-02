// SPDX-License-Identifier: GPL-3.0-only
//! Compile a trusted Rust crate root with an optional synchronous RustV
//! module. Reuse the portable driver's validation, target jobs and linker.
use super::{
    compile_sources, driver_path, link, incremental::ModuleFile, read_scoped_source, synchronous,
    targets, Libraries, LinkPlan, Result,
};
use crate::sdk_digest::Sha256;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) const USAGE: &str = "rustv1 build --rust-host HOST.rs [--sdk-crate NAME[@VERSION|#HASH] ...] [--test] [--deny-warnings] [TARGET OPTIONS] [MODULE.rv ...] -o OUTPUT | rustv1 sdk-crates [--versions | --variants] [--sdk-root DIR]";

#[derive(Clone, Default)]
pub(super) struct Config {
    // One --extern binding per Rust crate name, even with a qualified selector.
    crates: BTreeMap<String, String>,
    pub tests: bool,
    pub strict: bool,
}

impl Config {
    pub fn crates(&self) -> &BTreeMap<String, String> {
        &self.crates
    }

    #[cfg(not(rv_scanner))]
    pub fn requested(&self) -> bool {
        !self.crates.is_empty() || self.tests || self.strict
    }

    pub fn add(&mut self, selector: OsString) -> Result<()> {
        let selector = selector
            .into_string()
            .map_err(|_| "expected an SDK crate name")?;
        #[cfg(rv_scanner)]
        let name = super::scanner::rv_sdk_selector(selector.clone())
            .ok_or_else(|| format!("invalid SDK crate name {selector:?}"))?;
        #[cfg(not(rv_scanner))]
        let name = {
            let (name, valid) = if let Some((name, hash)) = selector.split_once('#') {
                (name, valid_hash(hash))
            } else if let Some((name, version)) = selector.split_once('@') {
                (name, valid_version(version))
            } else {
                (selector.as_str(), true)
            };
            if !valid || !valid_name(name) {
                return Err(format!("invalid SDK crate name {selector:?}"));
            }
            name.to_owned()
        };
        if self.crates.contains_key(&name) {
            return Err(format!("duplicate SDK crate {name}"));
        }
        self.crates.insert(name, selector);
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
            let slot = hash.finish();
            let dir = root.join(target).join("rust-host").join(&slot[..24]);
            let option = super::incremental::argument(&dir)?;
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
            for (name, selector) in &config.crates {
                let path = match index.get(selector) {
                    Some(Some(path)) => path,
                    Some(None) => {
                        return Err(format!(
                            "ambiguous SDK crate {selector} in {}. See sdk-crates --variants",
                            deps.display()
                        ))
                    }
                    None => {
                        return Err(format!(
                            "no precompiled SDK crate {selector} in {}",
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

#[cfg(not(rv_scanner))]
fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(not(rv_scanner))]
fn valid_hash(hash: &str) -> bool {
    !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

// These are exact Cargo version strings, never ranges or partial matches.
#[cfg(not(rv_scanner))]
fn valid_version(version: &str) -> bool {
    let valid_suffix = |s: &str| {
        s.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    };
    let mut core = version;
    for separator in ['+', '-'] {
        if let Some((value, suffix)) = core.split_once(separator) {
            if !valid_suffix(suffix) {
                return false;
            }
            core = value;
        }
    }
    core.split('.').count() == 3
        && core.split('.').all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

fn version_records(directory: &Path) -> Result<(PathBuf, String)> {
    let path = directory.join("rustv-crates.tsv");
    let data = match fs::read_to_string(&path) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    Ok((path, data))
}

#[cfg(not(rv_scanner))]
fn versions(directory: &Path) -> Result<BTreeMap<String, String>> {
    let (path, data) = version_records(directory)?;
    let mut versions = BTreeMap::new();
    for (i, line) in data.lines().enumerate() {
        let (file, version) = line.split_once('\t').unwrap_or_default();
        if !file.starts_with("lib")
            || !file.ends_with(".rlib")
            || file.contains(['/', '\\'])
            || !valid_version(version)
            || versions.insert(file.to_owned(), version.to_owned()).is_some()
        {
            return Err(format!(
                "{}:{}: invalid SDK crate version record",
                path.display(),
                i + 1
            ));
        }
    }
    Ok(versions)
}

// The host supplies directory entries and checks file types. Only an
// existing filename selected by the RustV catalog becomes a link path.
#[cfg(rv_scanner)]
pub(super) fn catalog(directory: &Path) -> Result<BTreeMap<String, Option<PathBuf>>> {
    use super::scanner::{rv_sdk_catalog, rv_sdk_versions, RvList};
    let (path, data) = version_records(directory)?;
    let versions = rv_sdk_versions(path.display().to_string(), data)?;
    let mut names = Vec::new();
    for entry in fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))? {
        let file = entry.map_err(|e| e.to_string())?.file_name();
        if let Ok(name) = file.into_string() {
            names.push(name);
        }
    }
    let entries = rv_sdk_catalog(versions, RvList::new(names), |name| directory.join(name).is_file());
    Ok(entries.into_map().into_iter()
        .map(|(key, file)| (key, file.map(|name| directory.join(name))))
        .collect())
}

// Cargo can build different feature sets for one crate. Keep an explicit
// ambiguity marker so neither the inventory nor linking chooses by order.
#[cfg(not(rv_scanner))]
pub(super) fn catalog(directory: &Path) -> Result<BTreeMap<String, Option<PathBuf>>> {
    let versions = versions(directory)?;
    let mut entries = BTreeMap::new();
    for entry in fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))? {
        let file = entry.map_err(|e| e.to_string())?.path();
        let Some(filename) = file.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some((name, hash)) = filename
            .strip_prefix("lib")
            .and_then(|s| s.strip_suffix(".rlib"))
            .and_then(|s| s.rsplit_once('-'))
        else {
            continue;
        };
        if valid_name(name) && valid_hash(hash) && file.is_file() {
            // Match full filenames in this pack only. Never turn a user
            // supplied selector into a path or guess a version from a hash.
            entries.insert(format!("{name}#{hash}"), Some(file.clone()));
            let mut record = |key| {
                entries
                    .entry(key)
                    .and_modify(|e| *e = None)
                    .or_insert_with(|| Some(file.clone()));
            };
            record(name.to_owned());
            // Metadata can label an existing artifact, never add a path.
            if let Some(version) = versions.get(filename) {
                record(format!("{name}@{version}"));
            }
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
    let mut libraries = Libraries {
        sdk_only: true,
        synchronous: true,
        host_declarations: true,
        ..Default::default()
    };
    let mut sources = Vec::with_capacity(inputs.len() + 1);
    for file in inputs.iter().map(Path::new) {
        if file.extension().is_none_or(|s| s != "rv") {
            return Err(format!("expected a synchronous .rv module\n{USAGE}"));
        }
        sources.push((file, read_scoped_source(file, false, &mut libraries.assets, None)?));
    }
    sources.sort_by(|(a, _), (b, _)| a.file_name().cmp(&b.file_name()).then(a.cmp(b)));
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
        incremental: options.incremental.as_deref(),
        checking: false,
        optimize,
        native: false,
        host: true,
        host_tests: options.host_config.tests,
        game_entry: None,
        shared: false,
        with_engine: false,
        interface: None,
    };
    let driver = driver_path()?;
    let lib = driver.parent().ok_or("missing compiler directory")?;
    options.build(lib, output, &sources, &plan, |library, target, staged| {
        link(&plan, library, staged, target)
    })
}
