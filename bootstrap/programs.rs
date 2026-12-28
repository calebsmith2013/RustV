// SPDX-License-Identifier: GPL-3.0-only
//! Build several independent programs with one set of portable target packs.
//! Keep compilation in this process and use a common staging directory.

use super::{Options, Result, Work};
use crate::{assets, check_output, compile_command, driver_path, rust_host, tokens};
use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
};

pub(super) const USAGE: &str =
    "rustv1 build --programs FILE.toml [--program NAME ...] --out-dir DIR [--target TRIPLE ... | --all-targets] [--sdk-root DIR] [--incremental-dir DIR | --cache-dir DIR [--incremental]] [--jobs N] [-O]";

#[derive(Default)]
struct Program {
    name: String,
    host: Option<PathBuf>,
    sources: Vec<PathBuf>,
    config: rust_host::Config,
}

impl Program {
    fn add_file(&mut self, root: &Path, value: &str, host: bool) -> Result<()> {
        let path = root.join(value);
        let file = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if !file.starts_with(root) || !file.is_file() {
            return Err(format!(
                "expected a file inside the project: {}",
                path.display()
            ));
        }
        if host {
            self.host = Some(path);
        } else {
            self.sources.push(path);
        }
        Ok(())
    }
}

fn read(driver: &Path, manifest: &Path) -> Result<(PathBuf, Vec<Program>)> {
    if !manifest.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(format!(
            "expected a regular manifest: {}",
            manifest.display()
        ));
    }
    let manifest = manifest.canonicalize().map_err(|e| e.to_string())?;
    let root = manifest.parent().ok_or("missing manifest directory")?;
    let data = program_fields(driver, &manifest)?;
    let programs = decode(root, &data)?;
    Ok((manifest, programs))
}

#[cfg(rv_prebuilt)]
fn program_fields(_driver: &Path, manifest: &Path) -> Result<String> {
    crate::workspace::read_toml(manifest, true)
}

#[cfg(not(rv_prebuilt))]
fn program_fields(driver: &Path, manifest: &Path) -> Result<String> {
    let helper = driver.with_file_name(format!("rustv-import{}", env::consts::EXE_SUFFIX));
    let output = std::process::Command::new(&helper)
        .arg("--programs")
        .arg(manifest)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", helper.display()))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    String::from_utf8(output.stdout).map_err(|_| "invalid program data".into())
}

#[cfg(rv_scanner)]
fn decode(root: &Path, data: &str) -> Result<Vec<Program>> {
    use super::super::scanner::{rv_sdk_program_fields, rv_SdkProgramField as Field};
    let mut programs = Vec::<Program>::new();
    rv_sdk_program_fields(data.into(), |field, value| {
        if let Field::v_Name = field {
            programs.push(Program { name: value, ..Program::default() });
            return Ok(());
        }
        let program = programs.last_mut().ok_or("missing program name")?;
        match field {
            Field::v_Host => program.add_file(root, &value, true)?,
            Field::v_Source => program.add_file(root, &value, false)?,
            Field::v_Crate => program.config.add(value.into())?,
            Field::v_Strict => program.config.strict = true,
            Field::v_Name => unreachable!(),
        }
        Ok(())
    })?;
    Ok(programs)
}

#[cfg(not(rv_scanner))]
fn decode(root: &Path, data: &str) -> Result<Vec<Program>> {
    let mut fields = data.split_terminator('\0');
    let mut programs = Vec::new();
    while let Some(key) = fields.next() {
        let value = fields.next().ok_or("incomplete program data")?;
        if key == "program" {
            programs.push(Program {
                name: value.to_owned(),
                ..Program::default()
            });
            continue;
        }
        let program = programs.last_mut().ok_or("missing program name")?;
        match key {
            "host" | "source" => program.add_file(root, value, key == "host")?,
            "crate" => program.config.add(value.into())?,
            "strict" => program.config.strict = true,
            _ => return Err("incompatible program manifest protocol".into()),
        }
    }
    if programs.is_empty() {
        return Err("empty program manifest".into());
    }
    Ok(programs)
}

// Selected programs check their own sources and embedded files at link time.
// Keep the same protection for omitted inputs without requiring their SDK
// packages, reading asset contents or translating a second program.
fn protect_omitted(programs: &[Program], existing: &[PathBuf]) -> Result<()> {
    if existing.is_empty() || programs.is_empty() {
        return Ok(());
    }
    let mut sources = BTreeSet::new();
    let mut inputs = BTreeSet::new();
    for program in programs {
        inputs.extend(program.host.iter().cloned());
        for file in &program.sources {
            let file = file.canonicalize().map_err(|e| e.to_string())?;
            if !sources.insert(file.clone()) {
                continue;
            }
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            if text.contains("embed_") {
                let words = tokens(&text, &mut Vec::new())
                    .map_err(|e| format!("{}: {e}", file.display()))?;
                for name in words.windows(3).filter_map(assets::embedded_path) {
                    let asset = file.with_file_name(name);
                    if asset.is_file() {
                        inputs.insert(asset);
                    }
                }
            }
        }
    }
    for file in inputs.into_iter().chain(sources) {
        for dest in existing {
            check_output(&file, dest)?;
        }
    }
    Ok(())
}

impl Options {
    pub(crate) fn build_programs(&self, manifest: &Path, flags: &[OsString]) -> Result<()> {
        let driver = driver_path()?;
        let (canonical, programs) = read(&driver, manifest)?;
        #[cfg(rv_scanner)]
        let (programs, omitted) = {
            use super::super::scanner::{rv_sdk_program_selection, RvList};
            let include = rv_sdk_program_selection(
                RvList::new(programs.iter().map(|p| p.name.clone()).collect()),
                RvList::new(self.selected.iter().cloned().collect()),
                manifest.display().to_string(),
                |name| format!("{name:?}"),
            )?;
            let mut selected = Vec::new();
            let mut omitted = Vec::new();
            for (program, enabled) in programs.into_iter().zip(include.into_vec()) {
                if enabled { selected.push(program); } else { omitted.push(program); }
            }
            (selected, omitted)
        };
        #[cfg(not(rv_scanner))]
        let (programs, omitted): (Vec<_>, Vec<_>) = {
            for name in &self.selected {
                if !programs.iter().any(|p| &p.name == name) {
                    return Err(format!(
                        "unknown program {name:?} in {}",
                        manifest.display()
                    ));
                }
            }
            programs
                .into_iter()
                .partition(|p| self.selected.is_empty() || self.selected.contains(&p.name))
        };
        let packs = self.packs(driver.parent().ok_or("missing compiler directory")?, false)?;
        let out = self.dir.as_ref().ok_or(USAGE)?;
        fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
        let out = out.canonicalize().map_err(|e| e.to_string())?;

        // Validate all selected outputs and named libraries before linking.
        let mut files = Vec::new();
        let mut existing = Vec::new();
        for pack in &packs {
            let dir = out.join(&pack.target);
            if dir.symlink_metadata().is_ok_and(|m| !m.is_dir()) {
                return Err(format!("expected a target directory: {}", dir.display()));
            }
            let crates = if programs.iter().any(|p| !p.config.crates().is_empty()) {
                rust_host::catalog(&pack.lib.join("stdlib-deps"))?
            } else {
                Default::default()
            };
            for program in &programs {
                #[cfg(rv_scanner)]
                super::super::scanner::rv_sdk_program_libraries(
                    program.name.clone(), pack.target.clone(),
                    super::super::scanner::RvList::new(program.config.crates().values().cloned().collect()),
                    |name| matches!(crates.get(&name), Some(Some(_))),
                )?;
                #[cfg(not(rv_scanner))]
                for name in program.config.crates().values() {
                    if !matches!(crates.get(name), Some(Some(_))) {
                        return Err(format!(
                            "{} on {}: missing or ambiguous SDK crate {name}",
                            program.name, pack.target
                        ));
                    }
                }
                let mut file = Path::new(&pack.target).join(&program.name);
                if pack.target.contains("-windows-") {
                    file.set_extension("exe");
                }
                let dest = out.join(&file);
                if dest.symlink_metadata().is_ok_and(|m| !m.is_file()) {
                    return Err(format!("refusing to replace non-file {}", dest.display()));
                }
                if dest.is_file() {
                    check_output(manifest, &dest)?;
                    existing.push(dest);
                }
                files.push(file);
            }
        }
        protect_omitted(&omitted, &existing)?;
        let existing: Arc<[PathBuf]> = existing.into();
        let cached = self.incremental.is_some() || self.cache.is_some();
        let stage = Work::stage(&out, cached.then_some(&canonical))?;
        let available = || thread::available_parallelism().map_or(1, usize::from);
        #[cfg(rv_scanner)]
        let (workers, jobs) = {
            let (workers, jobs) = super::super::scanner::rv_sdk_program_jobs(
                self.jobs.map(|n| n as u64), programs.len() as u64, packs.len() as u64,
                || available() as u64,
            );
            (workers as usize, jobs as usize)
        };
        #[cfg(not(rv_scanner))]
        let (workers, jobs) = {
            let budget = self.jobs.unwrap_or_else(|| available().min(3));
            let workers = (budget / packs.len()).max(1).min(programs.len());
            (workers, (budget / workers).min(packs.len()))
        };
        let next = AtomicUsize::new(0);
        let worker = || -> Result<()> {
            while let Some(program) = programs.get(next.fetch_add(1, Ordering::Relaxed)) {
                let mut args: Vec<OsString> = vec!["build".into(), "--sdk-only".into()];
                if flags
                    .iter()
                    .any(|flag| flag == "-O" || flag == "--optimize")
                {
                    args.push("-O".into());
                }
                args.extend(
                    program
                        .sources
                        .iter()
                        .map(|file| file.as_os_str().to_owned()),
                );
                args.extend(["-o".into(), program.name.as_str().into()]);
                let mut options = Options {
                    requested: packs.iter().map(|p| p.target.clone()).collect(),
                    root: self.root.clone(),
                    dir: Some(stage.0.clone()),
                    jobs: Some(jobs),
                    destinations: Some(existing.clone()),
                    rust_host: program.host.clone(),
                    host_config: program.config.clone(),
                    incremental: self.incremental.as_ref().map(|dir| dir.join(&program.name)),
                    ..Default::default()
                };
                if program.host.is_none() {
                    options.cache = self.cache.clone();
                    options.program_manifest = Some(canonical.clone());
                } else if self.cache.is_some()
                    && env::var_os("RUSTV_INCREMENTAL_DIR").is_none()
                    && env::var_os("RUSTV_FORCE_REBUILD").is_none()
                {
                    // Native hosts can include unlisted source files. Reuse
                    // backend work but never a cached executable.
                    options.incremental = self
                        .cache
                        .as_ref()
                        .map(|dir| dir.join("rust-hosts").join(&program.name));
                }
                compile_command(args, None, None, options, false)
                    .map_err(|e| format!("{}: build failed: {e}", program.name))?;
            }
            Ok(())
        };
        thread::scope(|scope| -> Result<()> {
            let mut handles = Vec::new();
            for _ in 1..workers {
                handles.push(
                    thread::Builder::new()
                        .stack_size(8 * 1024 * 1024)
                        .spawn_scoped(scope, worker)
                        .map_err(|e| e.to_string())?,
                );
            }
            let local = worker();
            for handle in handles {
                handle.join().map_err(|_| "program worker failed")??;
            }
            local
        })?;

        for file in &files {
            if !stage
                .0
                .join(file)
                .symlink_metadata()
                .is_ok_and(|m| m.is_file())
            {
                return Err(format!("missing program {}", file.display()));
            }
        }
        for pack in packs {
            fs::create_dir_all(out.join(pack.target)).map_err(|e| e.to_string())?;
        }
        for file in files {
            let dest = out.join(&file);
            crate::portable_reuse::publish(&stage.0.join(file), &dest, self.cache.is_some())
                .map_err(|e| format!("{}: {e}", dest.display()))?;
            println!("{}", dest.display());
        }
        Ok(())
    }
}
