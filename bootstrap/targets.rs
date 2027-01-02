// SPDX-License-Identifier: GPL-3.0-only
//! Native portable driver. Only the backend and library search path vary by target.
use super::{check_output, launch::Work, portable_reuse::Cache, LinkPlan, Result};
use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

#[path = "programs.rs"]
mod programs;
#[path = "target_export.rs"]
mod target_export;

const DEFAULT: &str = env!("RUSTV_PORTABLE_TARGET");
const USAGE: &str = "rustv1 build [--sdk-only] [-O] [--target TRIPLE ... | --all-targets] [--sdk-root DIR] [--out-dir DIR] [--incremental-dir DIR | --cache-dir DIR [--incremental]] [--jobs N] SOURCE ... -o OUTPUT | targets [--sdk-root DIR]";

pub(super) fn help() -> String {
    let hint = if headless().unwrap_or(false) {
        "Headless SDK. Run rustv1 doctor to check installed target packs."
    } else {
        "Try rustv new --lantern --template garden --with-tests song, then rustv test song or rustv play song --tests."
    };
    format!(
        "RustV {} (portable SDK)
{USAGE}
rustv sdk list | sdk add NAME [--from DIRECTORY] | sdk verify NAME (lantern, http, console)
rustv web [--playground] [--console [-O | -O3] [--simd]] PROJECT -o APP.html [-- ARG...]
rustv web [--console [-O | -O3] [--simd]] PROJECT -o APP.wasm
Use --console for text programs. With the standalone console component, use -O for compact code or -O3 for speed.
Add --simd for WebAssembly SIMD on compatible targets.
Use the offline manual for --playground and the Lantern component for compiled graphics.
{}
{}
{}
{}
Use --out-dir with multiple targets. List standard modules with rustv1 --modules [--sync | --web | --json].
{hint}",
        include_str!("../VERSION").trim(),
        super::rust_host::USAGE,
        super::synchronous::USAGE,
        programs::USAGE,
        target_export::USAGE,
    )
}

#[cfg(not(rv_scanner))]
pub(super) fn supports(module: &str) -> bool {
    !matches!(
        module,
        "archive" | "audio" | "desktop" | "document" | "git" | "lfs" | "mssql" |
        "parquet" | "service" | "syntax" | "vault"
    )
}

#[cfg(rv_scanner)]
pub(super) fn supports(module: &str) -> bool {
    super::capabilities::portable_standard(module, true, true)
}

const GRAPHICS: [&str; 3] = ["qr", "raster", "sdl"];

pub(super) fn headless() -> Result<bool> {
    let driver = super::driver_path()?;
    let kit = driver.parent().ok_or("missing compiler directory")?;
    // The seed compiler can list its capabilities before installing any packs.
    let installed = kit.join("targets").is_dir() || kit.join("sdk.version").is_file();
    Ok(installed && installed_packs(kit, &[])?.iter().any(|pack| pack.headless))
}

pub(super) fn http_installed() -> bool {
    super::driver_path().is_ok_and(|driver| {
        driver.with_file_name("components/http/librustv_http.rlib").is_file()
    })
}

pub(super) fn installed_modules() -> Result<Vec<&'static str>> {
    let headless = headless()?;
    let http = http_installed();
    Ok(super::STANDARD_MODULES
        .iter()
        .filter_map(|&(name, _)| {
            #[cfg(rv_scanner)]
            let allowed = super::capabilities::portable_standard(name, !headless, http);
            #[cfg(not(rv_scanner))]
            let allowed = supports(name) && (name != "http" || http) && !(headless && GRAPHICS.contains(&name));
            allowed.then_some(name)
        })
        .collect())
}

/// An embedded backend is relative to the native driver. Packs can live
/// elsewhere and never choose which host compiler to execute.
pub fn backend(pack: Option<&Path>) -> Result<Command> {
    let local = match pack {
        Some(path) => target_sysroot(path, &read(&path.join("sdk.version"))?),
        None => None,
    };
    let tools = super::driver_path()?
        .with_file_name("toolchain");
    if !tools.is_dir() {
        let mut command = Command::new("rustc");
        if let Some(root) = local {
            command.arg("--sysroot").arg(root);
        }
        return Ok(command);
    }
    let rust = tools.join("rust");
    let bin = rust
        .join("bin")
        .join(format!("rustc{}", env::consts::EXE_SUFFIX));
    if !bin.is_file() {
        return Err(format!("missing embedded compiler {}", bin.display()));
    }
    let mut command = Command::new(bin);
    #[cfg(target_os = "macos")]
    {
        let mut paths = vec![rust.join("lib")];
        if let Some(prior) = env::var_os("DYLD_LIBRARY_PATH") {
            paths.extend(env::split_paths(&prior));
        }
        let paths = env::join_paths(paths)
            .map_err(|e| format!("cannot configure the embedded Rust library path: {e}"))?;
        command.env("DYLD_LIBRARY_PATH", paths);
    }
    command.arg("--sysroot").arg(local.unwrap_or(rust));
    let zig = tools
        .join("zig")
        .join(format!("zig{}", env::consts::EXE_SUFFIX));
    if zig.is_file() && env::var_os("ZIG").is_none() {
        command.env("ZIG", zig);
    }
    Ok(command)
}

pub(super) fn sysroot() -> Result<PathBuf> {
    let tools = super::driver_path()?.with_file_name("toolchain");
    if tools.is_dir() {
        return Ok(tools.join("rust"));
    }
    let result = backend(None)?.args(["--print", "sysroot"]).output()
        .map_err(|e| format!("cannot locate the host Rust toolchain: {e}"))?;
    let path = PathBuf::from(std::str::from_utf8(&result.stdout)
        .map_err(|_| "invalid Rust sysroot path")?.trim_end());
    if !result.status.success() || !path.is_absolute() {
        return Err("rustc did not report an absolute sysroot".into());
    }
    Ok(path)
}

// A detached pack can supply the target standard library. The host
// compiler and linker always come from the original toolchain.
pub(super) fn target_sysroot(pack: &Path, manifest: &str) -> Option<PathBuf> {
    super::platform_runtime::profile(manifest).local.then(|| pack.join("target-std"))
}

#[cfg(rv_scanner)]
fn valid_triple(s: &str) -> bool {
    super::scanner::rv_valid_target(s.into())
}

#[cfg(not(rv_scanner))]
fn valid_triple(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

#[derive(Default)]
pub struct Options {
    pub(super) programs: Option<PathBuf>,
    // Identity of an already selected plain program, not a dispatch request.
    pub(super) program_manifest: Option<PathBuf>,
    selected: BTreeSet<String>,
    pub(super) incremental: Option<PathBuf>,
    destinations: Option<std::sync::Arc<[PathBuf]>>,
    pub(super) rust_host: Option<PathBuf>,
    pub(super) host_config: super::rust_host::Config,
    cache: Option<PathBuf>,
    root: Option<PathBuf>,
    crate_qualifier: Option<char>,
    requested: Vec<String>,
    all: bool,
    dir: Option<PathBuf>,
    jobs: Option<usize>,
}

impl Options {
    // Lantern's native libraries are compiled against the host kit only.
    pub(super) fn local_engine(&self) -> bool {
        #[cfg(rv_scanner)]
        {
            super::scanner::rv_sdk_local_engine(
                self.all, self.root.is_some(), env!("RUSTV_PORTABLE_HOST").into(),
                DEFAULT.into(), super::scanner::RvList::new(self.requested.clone()),
            )
        }
        #[cfg(not(rv_scanner))]
        {
            !self.all && self.root.is_none() && DEFAULT == env!("RUSTV_PORTABLE_HOST")
                && self.requested.iter().all(|target| target == DEFAULT)
        }
    }

    #[cfg(rv_scanner)]
    pub fn parse(args: Vec<OsString>) -> Result<(Vec<OsString>, Self)> {
        use super::scanner::{rv_sdk_options, rv_SdkHelp, RvList};
        let inherited = env::var_os("RUSTV_INCREMENTAL_DIR").filter(|v| !v.is_empty());
        let mut host_config = super::rust_host::Config::default();
        let help = rv_SdkHelp {
            p_build: USAGE.into(),
            p_export: target_export::USAGE.into(),
            p_crates: super::rust_host::USAGE.into(),
            p_programs: programs::USAGE.into(),
        };
        let words = args.iter().map(|arg| match arg.to_str() {
            Some(word) => (word.to_owned(), true),
            None => (arg.to_string_lossy().into_owned(), false),
        }).collect();
        let plan = rv_sdk_options(
            RvList::new(words),
            inherited.is_some(),
            env::var_os("RUSTV_FORCE_REBUILD").is_some(),
            help,
            |name| format!("{name:?}"),
            |selector| host_config.add(selector.into()),
        )?;
        host_config.tests = plan.p_tests;
        host_config.strict = plan.p_strict;
        // Use the original OS strings for paths, including non-UTF-8 values.
        let path = |i: u64| PathBuf::from(&args[i as usize]);
        let cache = plan.p_paths.p_cache.map(path);
        let incremental = if plan.p_cached {
            cache.as_ref().map(|dir| dir.join("rustv-incremental"))
        } else if plan.p_inherit {
            inherited.map(PathBuf::from)
        } else {
            plan.p_paths.p_incremental.map(path)
        };
        let options = Options {
            programs: plan.p_paths.p_programs.map(path),
            selected: plan.p_selected.as_set().clone(),
            incremental,
            rust_host: plan.p_paths.p_host.map(path),
            host_config,
            cache,
            root: plan.p_paths.p_root.map(path),
            crate_qualifier: plan.p_qualifier.chars().next(),
            requested: plan.p_targets.into_vec(),
            all: plan.p_all,
            dir: plan.p_paths.p_directory.map(path),
            jobs: plan.p_jobs.map(|n| n as usize),
            ..Options::default()
        };
        let rest = plan.p_rest.into_vec().into_iter().map(|i| args[i as usize].clone()).collect();
        Ok((rest, options))
    }

    #[cfg(not(rv_scanner))]
    pub fn parse(args: Vec<OsString>) -> Result<(Vec<OsString>, Self)> {
        let mut options = Options {
            incremental: env::var_os("RUSTV_INCREMENTAL_DIR").filter(|s| !s.is_empty()).map(PathBuf::from),
            ..Options::default()
        };
        let crates = args.first().is_some_and(|s| s == "sdk-crates");
        let list = crates || args.first().is_some_and(|s| s == "targets");
        let export = args.first().is_some_and(|s| s == "targets") && args.iter().any(|s| s == "--export");
        let usage = if export { target_export::USAGE } else { USAGE };
        if !list && args.first().is_none_or(|s| s != "build") {
            return Ok((args, options));
        }
        let mut cache_intermediates = false;
        let mut explicit = false;
        let mut rest = vec![args[0].clone()];
        let mut args = args.into_iter().skip(1);
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next()
                    .filter(|v| !v.is_empty() && !v.to_string_lossy().starts_with("--"))
                    .ok_or_else(|| format!("missing value for {}\n{usage}", flag.to_string_lossy()))
            };
            match flag.to_str() {
                Some("--export") if export && options.dir.is_none() => {
                    options.dir = Some(value()?.into())
                }
                Some("--sdk-root") if !export && options.root.is_none() => {
                    options.root = Some(value()?.into())
                }
                Some("--target") if (!list || export) && !options.all => {
                    let target = value()?.into_string().map_err(|_| "invalid target name")?;
                    if !valid_triple(&target) || options.requested.contains(&target) {
                        return Err(format!("invalid or duplicate target {target:?}"));
                    }
                    options.requested.push(target);
                }
                _ if export => return Err(target_export::USAGE.into()),
                Some("--variants") if crates && options.crate_qualifier.is_none() => {
                    options.crate_qualifier = Some('#');
                }
                Some("--versions") if crates && options.crate_qualifier.is_none() => {
                    options.crate_qualifier = Some('@');
                }
                _ if crates => return Err(super::rust_host::USAGE.into()),
                _ if list => return Err(USAGE.into()),
                Some("--programs") if options.programs.is_none() => {
                    options.programs = Some(value()?.into());
                }
                Some("--program") => {
                    let name = value()?.into_string().map_err(|_| "invalid program name")?;
                    if !options.selected.insert(name.clone()) {
                        return Err(format!("duplicate program selection {name:?}"));
                    }
                }
                Some("--native-host" | "--lantern-host" | "--sdl-host") => {
                    // The host owns its optional --test and module list.
                    rest.push(flag);
                    rest.extend(args);
                    break;
                }
                Some("--rust-host") if options.rust_host.is_none() => {
                    options.rust_host = Some(value()?.into());
                }
                Some("--sdk-crate") => options.host_config.add(value()?)?,
                Some("--test") if !options.host_config.tests => options.host_config.tests = true,
                Some("--deny-warnings") if !options.host_config.strict => {
                    options.host_config.strict = true;
                }
                Some("--sdk-only" | "--optimize" | "-O" | "--locked") => rest.push(flag),
                Some("--all-targets") if !options.all && options.requested.is_empty() => {
                    options.all = true
                }
                Some("--out-dir") if options.dir.is_none() => options.dir = Some(value()?.into()),
                Some("--cache-dir") if options.cache.is_none() => {
                    options.cache = Some(value()?.into())
                }
                Some("--incremental-dir") if !explicit => {
                    options.incremental = Some(value()?.into());
                    explicit = true;
                }
                Some("--incremental-dir") => return Err("duplicate --incremental-dir".into()),
                Some("--incremental") if !cache_intermediates => cache_intermediates = true,
                Some("--jobs") if options.jobs.is_none() => {
                    let jobs = value()?.to_string_lossy().parse::<usize>().unwrap_or(0);
                    if !(1..=64).contains(&jobs) {
                        return Err("--jobs must be between 1 and 64".into());
                    }
                    options.jobs = Some(jobs);
                }
                Some(flag) if flag.starts_with("--") => {
                    return Err(format!("unexpected {flag}\n{USAGE}"))
                }
                _ => {
                    rest.push(flag);
                    rest.extend(args);
                    break;
                }
            }
        }
        if explicit && (cache_intermediates || options.cache.is_some()) {
            return Err("use --incremental-dir or --cache-dir separately".into());
        }
        if cache_intermediates {
            let root = options.cache.as_ref().ok_or("--incremental requires --cache-dir DIR")?;
            if options.incremental.is_some() {
                return Err("use --incremental or RUSTV_INCREMENTAL_DIR separately".into());
            }
            options.incremental = Some(root.join("rustv-incremental"));
        }
        if env::var_os("RUSTV_FORCE_REBUILD").is_some() {
            options.incremental = None;
        }
        if !options.selected.is_empty() && options.programs.is_none() {
            return Err(format!("--program requires --programs FILE.toml\n{}", programs::USAGE));
        }
        if options.programs.is_some()
            && (options.dir.is_none()
                || options.rust_host.is_some()
                || options.host_config.requested()
                || rest
                    .iter()
                    .skip(1)
                    .any(|arg| arg != "--sdk-only" && arg != "--optimize" && arg != "-O"))
        {
            return Err(programs::USAGE.into());
        }
        if options.rust_host.is_none() && options.host_config.requested() {
            return Err(format!("expected --rust-host FILE.rs\n{}", super::rust_host::USAGE));
        }
        if options.rust_host.is_some() && options.cache.is_some() {
            return Err("--cache-dir cannot track Rust host modules and embedded files".into());
        }
        if options.all && options.dir.is_none() {
            return Err("--all-targets requires --out-dir".into());
        }
        if options.requested.len() > 1 && options.dir.is_none() {
            return Err("multiple targets require --out-dir".into());
        }
        Ok((rest, options))
    }

    fn root(&self, lib: &Path) -> PathBuf {
        if let Some(root) = &self.root {
            root.clone()
        } else if let Some(root) = env::var_os("RUSTV_TARGET_DIR").filter(|s| !s.is_empty()) {
            root.into()
        } else if lib.join("targets").is_dir() {
            lib.join("targets")
        } else {
            lib.to_owned()
        }
    }

    fn packs(&self, lib: &Path, list: bool) -> Result<Vec<Pack>> {
        let root = self.root(lib);
        let standalone = root.join("sdk.version").is_file();
        let discover = || -> Result<Vec<String>> {
            let mut names = Vec::new();
            if standalone {
                let manifest = read(&root.join("sdk.version"))?;
                names.push(field(&manifest, "target: ")?.to_owned());
            } else {
                for item in fs::read_dir(&root).map_err(|e| format!("{}: {e}", root.display()))? {
                    let item = item.map_err(|e| e.to_string())?;
                    if item.path().join("sdk.version").is_file() {
                        names.push(
                            item.file_name()
                                .into_string()
                                .map_err(|_| "invalid target directory")?,
                        );
                    }
                }
            }
            Ok(names)
        };
        #[cfg(rv_scanner)]
        let names = {
            use super::scanner::{rv_sdk_target_order, RvList};
            rv_sdk_target_order(
                RvList::new(self.requested.clone()), list || self.all,
                root.display().to_string(), DEFAULT.into(), || discover().map(RvList::new),
            )?.into_vec()
        };
        #[cfg(not(rv_scanner))]
        let names = {
            let mut names = self.requested.clone();
            if list || self.all {
                names.extend(discover()?);
                names.sort();
                if names.is_empty() {
                    return Err(format!("no target SDKs in {}", root.display()));
                }
            } else if names.is_empty() {
                names.push(DEFAULT.to_owned());
            }
            names
        };
        names
            .into_iter()
            .map(|target| {
                if !valid_triple(&target) {
                    return Err(format!("invalid target {target:?}"));
                }
                let lib = if standalone {
                    root.clone()
                } else {
                    root.join(&target)
                };
                Pack::open(lib, target)
            })
            .collect()
    }

    pub fn list(&self) -> Result<()> {
        let exe = super::driver_path()?;
        let kit = exe.parent().ok_or("missing compiler directory")?;
        if let Some(dir) = &self.dir {
            return target_export::export(kit, dir, &self.requested);
        }
        for pack in self.packs(kit, true)? {
            println!("{}", pack.target);
        }
        Ok(())
    }

    pub fn crates(&self) -> Result<()> {
        use std::io::{self, Write};
        let exe = super::driver_path()?;
        let mut out = io::stdout().lock();
        for pack in self.packs(exe.parent().ok_or("missing compiler directory")?, true)? {
            let index = super::rust_host::catalog(&pack.lib.join("stdlib-deps"))?;
            for (name, path) in index {
                let qualifier = name.chars().find(|&c| matches!(c, '#' | '@'));
                if path.is_some() && qualifier == self.crate_qualifier {
                    if let Err(error) = writeln!(out, "{} {name}", pack.target) {
                        if error.kind() == io::ErrorKind::BrokenPipe {
                            return Ok(());
                        }
                        return Err(error.to_string());
                    }
                }
            }
        }
        Ok(())
    }

    pub fn build(
        &self,
        lib: &Path,
        output: &Path,
        sources: &[(&Path, String)],
        plan: &LinkPlan<'_>,
        link: impl Fn(&Path, &str, &Path) -> Result<()> + Sync,
    ) -> Result<()> {
        let imports = plan.libraries;
        // A program set links to a private directory. Protect every final
        // destination against inputs of every program, including assets.
        if let Some(destinations) = &self.destinations {
            for dest in destinations.iter() {
                for (source, _) in sources {
                    check_output(source, dest)?;
                }
                imports.assets.check_output(dest)?;
            }
        }
        let packs = self.packs(lib, false)?;
        let mut jobs = Vec::new();
        let mut outputs = BTreeSet::new();
        for pack in packs {
            #[cfg(rv_scanner)]
            {
                use super::scanner::{rv_sdk_check_link, rv_PackLink, RvList};
                let request = rv_PackLink {
                    p_target: pack.target.clone(),
                    p_host: env!("RUSTV_PORTABLE_HOST").into(),
                    p_headless: pack.headless,
                    p_lantern: imports.lantern,
                    p_interface: plan.interface.map(str::to_owned),
                    p_graphics: RvList::new(GRAPHICS.into_iter().map(str::to_owned).collect()),
                    p_modules: RvList::new(imports.standard.iter().cloned().collect()),
                    p_packages: RvList::new(imports.packages.iter().cloned().collect()),
                };
                rv_sdk_check_link(request, |name| pack.require(&name))?;
            }
            #[cfg(not(rv_scanner))]
            {
                if imports.standard.contains("http") {
                    if pack.target != env!("RUSTV_PORTABLE_HOST") {
                        return Err(format!("{}: the portable HTTP client requires a matching native-host kit", pack.target));
                    }
                    pack.require("components/http/librustv_http.rlib")?;
                }
                if pack.headless {
                    let missing = GRAPHICS.into_iter().find(|name| imports.standard.contains(*name))
                        .or_else(|| imports.lantern.then_some("lantern"));
                    if let Some(module) = missing {
                        return Err(format!(
                            "{}: {module} is unavailable in a headless SDK. Prepare the pack without --headless",
                            pack.target
                        ));
                    }
                }
                if imports.lantern {
                    pack.require("librustv_lantern.rlib")?;
                    if let Some(interface) = plan.interface {
                        pack.require(interface)?;
                    }
                }
                for package in &imports.packages {
                    pack.require(&format!("packages/lib{package}.rlib"))
                        .map_err(|_| {
                            format!(
                                "{}: package {package} is missing from the installed SDK",
                                pack.target
                            )
                        })?;
                }
            }
            let path = if let Some(dir) = &self.dir {
                let name = output
                    .file_name()
                    .filter(|s| *s == output.as_os_str())
                    .ok_or("--out-dir needs a single file name after -o")?;
                let parent = dir.join(&pack.target);
                fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                let mut path = parent.join(name);
                #[cfg(rv_scanner)]
                let append_exe = super::scanner::rv_sdk_exe_suffix(
                    pack.target.clone(), name.to_string_lossy().into_owned(),
                );
                #[cfg(not(rv_scanner))]
                let append_exe = pack.target.contains("-windows-")
                    && !name.to_string_lossy().to_ascii_lowercase().ends_with(".exe");
                if append_exe {
                    path.as_mut_os_string().push(".exe");
                }
                path
            } else {
                output.to_owned()
            };
            for (source, _) in sources {
                check_output(source, &path)?;
            }
            imports.assets.check_output(&path)?;
            let job = Job::stage(pack, path, plan.incremental.is_some())?;
            if !outputs.insert(job.output.clone()) {
                return Err(format!("two targets would write {}", job.output.display()));
            }
            jobs.push(job);
        }
        let available = || thread::available_parallelism().map_or(1, usize::from);
        #[cfg(rv_scanner)]
        let count = super::scanner::rv_sdk_link_jobs(
            self.jobs.map(|n| n as u64), jobs.len() as u64, || available() as u64,
        ) as usize;
        #[cfg(not(rv_scanner))]
        let count = self.jobs.unwrap_or_else(|| available().min(3)).min(jobs.len());
        let next = AtomicUsize::new(0);
        let cache = self
            .cache
            .as_ref()
            .and_then(|dir| Cache::open(dir, sources, output, plan));
        let worker = || -> Result<()> {
            while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                let pack = &job.pack;
                let entry = || {
                    cache
                        .as_ref()
                        .and_then(|cache| cache.entry(&pack.lib, &pack.target))
                };
                let saved = entry();
                if saved.as_ref().is_some_and(|item| item.restore(&job.staged)) {
                    eprintln!("reused {} {}", pack.target, job.output.display());
                    continue;
                }
                link(&pack.lib, &pack.target, &job.staged)
                    .map_err(|e| format!("{}: {e}", pack.target))?;
                if !job.staged.is_file() {
                    return Err(format!(
                        "{}: linker did not create {}",
                        pack.target,
                        job.staged.display()
                    ));
                }
                if let Some(item) = saved {
                    if entry().as_ref() == Some(&item) {
                        let _ = item.store(&job.staged);
                    }
                }
            }
            Ok(())
        };
        if jobs.len() == 1 || count == 1 {
            worker()?;
        } else {
            thread::scope(|scope| {
                let threads: Vec<_> = (0..count)
                    .map(|_| scope.spawn(worker))
                    .collect();
                let mut errors = Vec::new();
                for handle in threads {
                    if let Err(e) = handle.join().map_err(|_| "backend worker failed")? {
                        errors.push(e);
                    }
                }
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join("\n"))
                }
            })?;
        }
        // Link every file before replacing any previous executable. Each
        // rename stays on its own filesystem. Publication is per file.
        for job in &jobs {
            super::portable_reuse::publish(&job.staged, &job.output, self.cache.is_some())
                .map_err(|e| format!("{}: {e}", job.output.display()))?;
            if self.dir.is_some() && self.destinations.is_none() {
                println!("{} {}", job.pack.target, job.output.display());
            }
        }
        Ok(())
    }
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(rv_scanner)]
fn field(manifest: &str, key: &str) -> Result<String> {
    super::scanner::rv_sdk_field(
        super::scanner::RvList::new(manifest.lines().map(str::to_owned).collect()),
        key.into(),
    )
}

#[cfg(not(rv_scanner))]
fn field<'a>(manifest: &'a str, key: &str) -> Result<&'a str> {
    let mut values = manifest.lines().filter_map(|line| line.strip_prefix(key));
    let value = values
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing SDK field {key}"))?;
    if values.next().is_some() {
        return Err(format!("duplicate SDK field {key}"));
    }
    Ok(value)
}

/// Private, NUL-separated interface for tools/native_pack.py. Use the same
/// pack validation and linker configuration as a standalone portable build.
/// The host's Cargo, build scripts and procedural macros keep their sysroot.
pub(super) fn project_target(root: &Path, name: &std::ffi::OsStr) -> Result<()> {
    use std::io::Write;
    let name = name.to_str().ok_or("invalid target name")?;
    let options = Options {
        root: Some(root.to_owned()),
        requested: vec![name.to_owned()],
        ..Default::default()
    };
    let pack = options
        .packs(root, false)?
        .pop()
        .ok_or("missing project target")?;
    let manifest = read(&pack.lib.join("sdk.version"))?;
    let locate = |local: bool| -> Result<PathBuf> {
        if local {
            return Ok(pack.lib.join("target-std"));
        }
        // Only our own installation can use the bundled standard library
        // without an export. A separate kit must supply its target-std.
        let driver = super::driver_path()?;
        let kit = driver.parent().ok_or("missing compiler directory")?;
        let targets = kit.join("targets");
        let local = if targets.is_dir() {
            targets.join(name)
        } else {
            kit.to_owned()
        };
        if !local.is_dir()
            || local.canonicalize().map_err(|e| e.to_string())?
                != pack.lib.canonicalize().map_err(|e| e.to_string())?
        {
            return Err("use targets --export for a native target from another kit".into());
        }
        let root = kit.join("toolchain/rust");
        target_export::libraries(&root, name)?;
        Ok(root)
    };
    let verify = || super::platform_runtime::verify(&pack.lib, &pack.target, &manifest);
    #[cfg(rv_scanner)]
    let sysroot = super::scanner::rv_sdk_project_runtime(manifest.clone(), locate, verify)?;
    #[cfg(not(rv_scanner))]
    let sysroot = {
        let runtime = super::platform_runtime::profile(&manifest);
        let root = locate(runtime.local)?;
        if !runtime.exportable {
            return Err("the exported project target needs a prebuilt runtime".into());
        }
        verify()?;
        root
    };
    let mut backend = Command::new("rustc");
    backend.arg("--sysroot").arg(sysroot);
    #[cfg(rv_scanner)]
    let linker = super::scanner::rv_sdk_project_linker(name.into());
    #[cfg(not(rv_scanner))]
    let linker = format!("CARGO_TARGET_{}_LINKER", name.replace('-', "_").to_ascii_uppercase());
    if env::var_os(linker).is_none() {
        super::platform_runtime::configure(&mut backend, &pack.lib, name)?;
    }
    let lld = backend
        .get_envs()
        .find_map(|(key, value)| {
            if key == "RUSTV_NATIVE_LLD" {
                value
            } else {
                None
            }
        })
        .unwrap_or_default();
    let args = std::iter::once(lld).chain(backend.get_args());
    #[cfg(rv_scanner)]
    let bytes = {
        let mut args = args;
        super::scanner::rv_sdk_project_arguments(backend.get_args().len() as u64 + 1, |_| {
            args.next()?.to_str().map(str::to_owned)
        })?.into_bytes()
    };
    #[cfg(not(rv_scanner))]
    let bytes = {
        let mut bytes = Vec::new();
        for item in args {
            let arg = item.to_str().ok_or("project target paths must be UTF-8")?;
            if arg.contains('\x1f') {
                return Err("project target path contains a Cargo argument separator".into());
            }
            bytes.extend_from_slice(arg.as_bytes());
            bytes.push(0);
        }
        bytes
    };
    std::io::stdout()
        .lock()
        .write_all(&bytes)
        .map_err(|e| e.to_string())
}

/// Diagnostic checks describe the kit next to the driver, even when a
/// particular project selects additional targets with RUSTV_TARGET_DIR.
pub(super) fn installed(kit: &Path) -> Result<Vec<(String, PathBuf)>> {
    Ok(installed_packs(kit, &[])?
        .into_iter()
        .map(|pack| (pack.target, pack.lib))
        .collect())
}

fn installed_packs(kit: &Path, names: &[String]) -> Result<Vec<Pack>> {
    // Export only the requested packs, even if another target is incomplete.
    // As with doctor, ignore a project-specific RUSTV_TARGET_DIR.
    let targets = kit.join("targets");
    #[cfg(rv_scanner)]
    let root = {
        let multiple = targets.is_dir();
        super::scanner::rv_sdk_export_targets(
            super::scanner::RvList::new(names.to_vec()),
            multiple,
            |name| targets.join(name).join("sdk.version").is_file(),
            || field(&read(&kit.join("sdk.version"))?, "target: "),
        )?;
        if multiple { targets } else { kit.to_owned() }
    };
    #[cfg(not(rv_scanner))]
    let root = if targets.is_dir() {
        for name in names {
            if !targets.join(name).join("sdk.version").is_file() {
                return Err(format!("target not installed: {name}"));
            }
        }
        targets
    } else {
        if !names.is_empty() {
            let manifest = read(&kit.join("sdk.version"))?;
            let target = field(&manifest, "target: ")?;
            if let Some(name) = names.iter().find(|name| name.as_str() != target) {
                return Err(format!("target not installed: {name}"));
            }
        }
        kit.to_owned()
    };
    let options = Options {
        root: Some(root),
        requested: names.to_vec(),
        ..Options::default()
    };
    options.packs(kit, names.is_empty())
}

struct Pack {
    lib: PathBuf,
    target: String,
    headless: bool,
}

impl Pack {
    fn open(lib: PathBuf, target: String) -> Result<Self> {
        let manifest = read(&lib.join("sdk.version"))?;
        #[cfg(rv_scanner)]
        let (headless, detached) = super::scanner::rv_sdk_pack(
            manifest, lib.display().to_string(), target.clone(),
            env!("RUSTV_PORTABLE_HOST").into(), env!("RUSTV_RUSTC_COMMIT").into(),
            include_str!("../VERSION").into(), || read(&lib.join("VERSION")),
        )?;
        #[cfg(not(rv_scanner))]
        let (headless, detached) = {
            let actual = field(&manifest, "target: ")?;
            if actual != target || !manifest.lines().any(|line| line == "portable") {
                return Err(format!(
                    "{}: expected portable target {target}, found {actual}",
                    lib.display()
                ));
            }
            if field(&manifest, "host: ")? != env!("RUSTV_PORTABLE_HOST")
                || field(&manifest, "commit-hash: ")? != env!("RUSTV_RUSTC_COMMIT")
                || read(&lib.join("VERSION"))?.trim() != include_str!("../VERSION").trim()
            {
                return Err(format!(
                    "{target}: incompatible host or compiler version in {}",
                    lib.display()
                ));
            }
            (manifest.lines().any(|line| line == "headless"), target_sysroot(&lib, &manifest).is_some())
        };
        if detached {
            target_export::libraries(&lib.join("target-std"), &target)?;
        }
        let pack = Self { lib, target, headless };
        pack.require("librustv_std.rlib")?;
        pack.require("librustv_modules.rlib")?;
        if !pack.lib.join("stdlib-deps").is_dir() {
            return Err(format!("{}: missing stdlib-deps", pack.target));
        }
        Ok(pack)
    }

    fn require(&self, name: &str) -> Result<()> {
        if !self.lib.join(name).is_file() {
            return Err(format!(
                "{}: missing {}",
                self.target,
                self.lib.join(name).display()
            ));
        }
        Ok(())
    }
}

struct Job {
    pack: Pack,
    output: PathBuf,
    staged: PathBuf,
    _stage: Work,
}

impl Job {
    fn stage(pack: Pack, path: PathBuf, incremental: bool) -> Result<Self> {
        let name = path.file_name().ok_or("missing output name")?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let parent = parent
            .canonicalize()
            .map_err(|e| format!("{}: {e}", parent.display()))?;
        let output = parent.join(name);
        if output.symlink_metadata().is_ok_and(|m| !m.is_file()) {
            return Err(format!("refusing to replace non-file {}", output.display()));
        }
        let stage = Work::stage(&parent, incremental.then_some(&output))?;
        Ok(Self {
            pack,
            output,
            staged: stage.0.join(name),
            _stage: stage,
        })
    }
}
