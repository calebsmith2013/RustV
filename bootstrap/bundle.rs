// SPDX-License-Identifier: GPL-3.0-only
//! A private staging directory keeps compiler output, machine-local
//! manifests and partial archives out of the delivered application.
//! RustV reads the native dependencies, emits the report and writes ZIPs.
use super::{
    driver_path,
    json,
    launch::Work,
    library, run_args,
    workspace::{self, Project},
    Result,
};
#[cfg(not(rv_scanner))]
use super::json::quote;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    process::Command,
};

#[path = "bundle_input.rs"]
mod input;

const USAGE: &str = "usage: rustv bundle [PROJECT | SOURCE.rv] [--locked] [-O] -o DIRECTORY|APP.zip
    [--executable FILE] [--library FILE] [--host-library NAME] [--notice FILE]
    Supply --executable to package an existing native application.
    Repeat --library and --notice for additional runtime files and notices.
    Use --host-library to declare a dependency installed by the recipient.";
const SOURCES: &[(&str, &str)] = &[
    ("image.rv", include_str!("../tools/application_image.rv")),
    (
        "dependencies.rv",
        include_str!("../tools/application_dependencies.rv"),
    ),
    (
        "archive.rv",
        include_str!("../tools/application_archive.rv"),
    ),
    ("paths.rv", include_str!("../compiler/bundle_paths.rv")),
    ("zip.rv", include_str!("../core/compression/zip_layout.rv")),
];
const LOADER: &str = "ld-linux-x86-64.so.2";

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn text(name: &OsStr) -> Result<&str> {
    name.to_str()
        .ok_or_else(|| "application paths must be UTF-8".into())
}

#[cfg(not(rv_scanner))]
fn list(values: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let data: Vec<_> = values
        .into_iter()
        .map(|name| quote(name.as_ref()))
        .collect();
    format!("[{}]", data.join(","))
}

#[cfg(not(rv_scanner))]
fn many(args: &mut Vec<OsString>, option: &str) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    while let Some(i) = args.iter().position(|arg| arg == option) {
        args.remove(i);
        if i == args.len() || args[i].is_empty() || args[i].to_string_lossy().starts_with('-') {
            return Err(format!("expected a value after {option}"));
        }
        paths.push(PathBuf::from(args.remove(i)));
    }
    Ok(paths)
}

fn tool(work: &Path, runtime: bool, sizes: Vec<u64>) -> Result<PathBuf> {
    let exe = work.join(format!("package{}", env::consts::EXE_SUFFIX));
    let mut args = vec!["build".into(), "--sdk-only".into()];
    #[cfg(rv_scanner)]
    let optimize = super::scanner::rv_bundle_fast_tool(runtime, super::scanner::RvList::new(sizes));
    #[cfg(not(rv_scanner))]
    let optimize = runtime || sizes.into_iter().fold(0_u64, u64::saturating_add) >= 8 << 20;
    if optimize {
        args.push("-O".into());
    }
    for &(name, source) in SOURCES {
        let file = work.join(name);
        fs::write(&file, source).map_err(error)?;
        args.push(file.into_os_string());
    }
    args.extend(["-o".into(), exe.clone().into_os_string()]);
    run_args(args, None)?;
    Ok(exe)
}

fn invoke(tool: &Path, inputs: &[&Path]) -> Result<Vec<u8>> {
    let run = Command::new(tool).args(inputs).output().map_err(error)?;
    if !run.status.success() {
        return Err(format!(
            "cannot package application: {}",
            String::from_utf8_lossy(&run.stderr).trim()
        ));
    }
    Ok(run.stdout)
}

#[cfg(rv_scanner)]
fn component(name: &str) -> Result<()> {
    if super::scanner::rv_bundle_component(name.into()) {
        Ok(())
    } else {
        Err(format!("invalid application file name {name:?}"))
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn component(name: &str) -> Result<()> {
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_lowercase();
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name.contains(['/', '\\', ':', '"', '*', '?', '<', '>', '|'])
        || name.chars().any(char::is_control)
        || matches!(
            base.as_str(),
            "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
                | "com¹" | "com²" | "com³" | "lpt¹" | "lpt²" | "lpt³"
        )
        || matches!(
            base.as_bytes(),
            [b'c', b'o', b'm', b'0'..=b'9'] | [b'l', b'p', b't', b'0'..=b'9']
        )
    {
        return Err(format!("invalid application file name {name:?}"));
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod scoped_tests {
    use super::{error, Stage};
    use crate::workspace::Unit;
    use std::{fs, path::Path};

    #[test]
    fn nested_project_asset_cannot_copy_from_swapped_ancestor() -> Result<(), String> {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("rustv-bundle-stage-{}", std::process::id()));
        fs::create_dir(&base).map_err(error)?;
        let result = (|| {
            let package = base.join("package");
            let outside = base.join("outside");
            fs::create_dir_all(package.join("assets")).map_err(error)?;
            fs::create_dir(&outside).map_err(error)?;
            fs::write(package.join("assets/data"), b"public").map_err(error)?;
            fs::write(outside.join("data"), b"secret").map_err(error)?;
            let unit = Unit::for_resource_test(&package)?;
            let mut stage = Stage::new(base.join("staged"))?;
            stage.copy_resource(&unit, Path::new("assets/data"), Path::new("good"))?;
            assert_eq!(fs::read(base.join("staged/good")).map_err(error)?, b"public");
            fs::rename(package.join("assets"), package.join("saved")).map_err(error)?;
            symlink(&outside, package.join("assets")).map_err(error)?;
            assert!(stage.copy_resource(&unit, Path::new("assets/data"), Path::new("bad")).is_err());
            assert!(!base.join("staged/bad").exists());
            Ok(())
        })();
        fs::remove_dir_all(&base).map_err(error)?;
        result
    }
}

fn portable(relative: &Path) -> Result<String> {
    let mut names = vec![];
    for part in relative.components() {
        let Component::Normal(part) = part else {
            return Err(format!(
                "expected a relative file name: {}",
                relative.display()
            ));
        };
        let item = text(part)?;
        component(item)?;
        names.push(item);
    }
    let name = names.join("/");
    if name.is_empty() || name.len() > 240 {
        return Err(format!("invalid application path {name:?}"));
    }
    Ok(name)
}

fn regular(source: &Path) -> Result<input::RegularInput> {
    input::RegularInput::open(source).map_err(|e| {
        if e.kind() == io::ErrorKind::InvalidData {
            format!("expected a regular file up to 512 MiB: {}", source.display())
        } else {
            format!("{}: {e}", source.display())
        }
    })
}

struct Stage {
    root: PathBuf,
    files: BTreeSet<String>,
    executable: BTreeSet<String>,
    seen: BTreeSet<String>,
    size: u64,
}

impl Stage {
    fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir(&root).map_err(error)?;
        Ok(Self {
            root,
            files: BTreeSet::new(),
            executable: BTreeSet::new(),
            seen: BTreeSet::from(["sha256sums".to_owned()]),
            size: 0,
        })
    }

    fn put(&mut self, relative: &Path, source: impl Read, size: u64, run: bool) -> Result<String> {
        let name = portable(relative)?;
        if !self.seen.insert(name.to_lowercase()) {
            return Err(format!("duplicate application file {name}"));
        }
        #[cfg(rv_scanner)]
        let next = super::scanner::rv_bundle_capacity(self.size, self.files.len() as u64, size);
        #[cfg(not(rv_scanner))]
        let next = self.size.checked_add(size)
            .filter(|&n| n <= 2 << 30 && self.files.len() < 4095);
        self.size = next.ok_or("application exceeds 2 GiB or 4096 files")?;
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).map_err(error)?;
        let mut file = fs::File::create_new(&path).map_err(|e| format!("{name}: {e}"))?;
        if io::copy(&mut source.take(size + 1), &mut file).map_err(error)? != size {
            return Err(format!("{name} changed during packaging"));
        }
        file.flush().map_err(error)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(if run { 0o755 } else { 0o644 }))
                .map_err(error)?;
        }
        if run {
            self.executable.insert(name.clone());
        }
        self.files.insert(name.clone());
        Ok(name)
    }

    fn copy(&mut self, source: &Path, relative: &Path, run: bool) -> Result<String> {
        let input = regular(source)?;
        self.put(relative, input.file, input.size, run)
    }

    fn copy_resource(&mut self, unit: &workspace::Unit, source: &Path, target: &Path) -> Result<String> {
        let input = input::RegularInput::from_file(unit.open_resource(source)?)
            .map_err(|e| format!("{}: {e}", unit.root.join(source).display()))?;
        self.put(target, input.file, input.size, false)
    }

    fn write(&mut self, name: &str, bytes: &[u8], run: bool) -> Result<()> {
        self.put(Path::new(name), bytes, bytes.len() as u64, run)
            .map(|_| ())
    }

    fn notices(&mut self, folder: &Path, relative: &Path) -> Result<()> {
        if !folder.is_dir() {
            return Ok(());
        }
        for entry in fs::read_dir(folder).map_err(error)? {
            let entry = entry.map_err(error)?;
            let path = entry.path();
            let target = relative.join(entry.file_name());
            if entry.file_type().map_err(error)?.is_dir() {
                self.notices(&path, &target)?;
            } else {
                self.copy(&path, &target, false)?;
            }
        }
        Ok(())
    }

    fn sdk_notices(&mut self, kit: &Path) -> Result<()> {
        self.write("notices/sdk/LICENSE", include_bytes!("../LICENSE"), false)?;
        self.write(
            "notices/sdk/RUNTIME-EXCEPTION.md",
            include_bytes!("../RUNTIME-EXCEPTION.md"),
            false,
        )?;
        self.write("notices/sdk/CREDITS.md", include_bytes!("../CREDITS.md"), false)?;
        self.write(
            "notices/sdk/LICENSE.color.txt",
            include_bytes!("../core/color/LICENSE.color.txt"),
            false,
        )?;
        self.write(
            "notices/sdk/LICENSE.math.txt",
            include_bytes!("../core/math/LICENSE.math.txt"),
            false,
        )?;
        self.write(
            "notices/sdk/LICENSE.syntax.txt",
            include_bytes!("../core/syntax/LICENSE.syntax.txt"),
            false,
        )?;
        self.write(
            "notices/sdk/LICENSE.unicode.txt",
            include_bytes!("../core/unicode/LICENSE.unicode.txt"),
            false,
        )?;
        self.write(
            "notices/sdk/LICENSE.roots.txt",
            include_bytes!("../core/net/LICENSE.roots.txt"),
            false,
        )?;
        self.write(
            "notices/sdk/LICENSE.zones.txt",
            include_bytes!("../core/time/LICENSE.zones.txt"),
            false,
        )?;
        #[cfg(rv_scanner)]
        {
            use super::scanner::{rv_bundle_notices, rv_BundleNotice as Notice};
            rv_bundle_notices(
                |name| kit.join(name).is_dir(),
                |name| kit.join(name).is_file(),
                |kind, source, target| {
                    let from = kit.join(source);
                    let to = Path::new("notices/sdk").join(target);
                    match kind {
                        Notice::v_Directory => self.notices(&from, &to),
                        Notice::v_File => self.copy(&from, &to, false).map(|_| ()),
                        Notice::v_Registry => self.registry_notices(&from, &to),
                    }
                },
            )
        }
        #[cfg(not(rv_scanner))]
        {
            for (source, dest) in [
                ("licenses", "dependencies"),
                ("backend/licenses", "backend"),
                ("toolchain/rust/share/doc/rust/licenses", "rust"),
                ("runtime-notices", "runtime"),
                ("components/lantern/licenses", "lantern"),
                ("components/http/licenses", "http"),
            ] {
                self.notices(&kit.join(source), &Path::new("notices/sdk").join(dest))?;
            }
            let library_notice = kit.join("toolchain/rust/share/doc/rust/COPYRIGHT-library.html");
            if library_notice.is_file() {
                self.copy(
                    &library_notice,
                    Path::new("notices/sdk/rust/COPYRIGHT-library.html"),
                    false,
                )?;
            }
            // Source builds have an unpacked Cargo mirror instead of a release
            // notice directory. Include the notices shipped by those packages.
            if !kit.join("licenses").is_dir() && kit.join("registry").is_dir() {
                self.registry_notices(&kit.join("registry"), Path::new("notices/sdk/dependencies"))?;
            }
            Ok(())
        }
    }

    fn registry_notices(&mut self, registry: &Path, relative: &Path) -> Result<()> {
        for package in fs::read_dir(registry).map_err(error)? {
            let package = package.map_err(error)?;
            if !package.file_type().map_err(error)?.is_dir() {
                continue;
            }
            let target = relative.join(package.file_name());
            for file in fs::read_dir(package.path()).map_err(error)? {
                let file = file.map_err(error)?;
                let name = file.file_name();
                #[cfg(rv_scanner)]
                let notice = super::scanner::rv_bundle_registry_name(name.to_string_lossy().into_owned());
                #[cfg(not(rv_scanner))]
                let notice = {
                    let upper = name.to_string_lossy().to_ascii_uppercase();
                    ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"]
                        .iter().any(|p| upper.starts_with(p))
                };
                if notice && file.file_type().map_err(error)?.is_file() {
                    self.copy(&file.path(), &target.join(name), false)?;
                }
            }
        }
        Ok(())
    }

    #[cfg(rv_scanner)]
    fn project(&mut self, project: &Project) -> Result<(Vec<String>, Vec<String>)> {
        let root = project.root.canonicalize().map_err(error)?;
        let units = project.units.iter().collect::<Vec<_>>();
        let (assets, packages) = super::scanner::rv_bundle_project(
            units.len() as u64,
            |i| {
                let (id, unit) = units[i as usize];
                (*id == root, project.packages.owner(&unit.files[0]).to_owned())
            },
            |i| {
                let unit = units[i as usize].1;
                (unit.name.clone(), unit.resources.version.clone())
            },
            |i, prefix, directory| {
                let unit = units[i as usize].1;
                let mut assets = vec![];
                for asset in &unit.resources.assets {
                    assets.push(self.copy_resource(unit, asset, &Path::new(&prefix).join(asset))?);
                }
                for notice in library::notices(unit)? {
                    self.copy_resource(unit, &notice, &Path::new(&directory).join(&notice))?;
                }
                Ok(super::scanner::RvList::new(assets))
            },
        )?;
        Ok((assets.into_vec(), packages.into_vec()))
    }

    #[cfg(not(rv_scanner))]
    fn project(&mut self, project: &Project) -> Result<(Vec<String>, Vec<String>)> {
        let root = project.root.canonicalize().map_err(error)?;
        let mut units = project.units.iter().collect::<Vec<_>>();
        units.sort_by_key(|(id, unit)| (**id != root, project.packages.owner(&unit.files[0])));
        let mut assets = vec![];
        let mut packages = vec![];
        for (i, (id, unit)) in units.into_iter().enumerate() {
            let label = if *id == root {
                "application".to_owned()
            } else {
                format!("dep-{i:04}")
            };
            let version = unit
                .resources
                .version
                .as_ref()
                .map(|v| format!("@{v}"))
                .unwrap_or_default();
            packages.push(format!("{label} {}{version}", unit.name));
            for asset in &unit.resources.assets {
                let target = if *id == root {
                    asset.clone()
                } else {
                    Path::new("dependencies").join(&label).join(asset)
                };
                assets.push(self.copy_resource(unit, asset, &target)?);
            }
            for notice in library::notices(unit)? {
                self.copy_resource(unit, &notice, &Path::new("notices").join(&label).join(&notice))?;
            }
        }
        Ok((assets, packages))
    }
}

// Linux first runs the loader from the application directory, so the
// kernel never needs a path to a particular SDK installation. Keep the
// loader beside the executable for process.executable().parent().
#[cfg(rv_scanner)]
use super::scanner::rv_bundle_launcher as launcher;
#[cfg(not(rv_scanner))]
fn launcher(runtime: bool) -> String {
    let start = r#"#!/bin/sh
set -eu
case "$0" in */*) parent=${0%/*} ;; *) parent=. ;; esac
case "$parent" in /*) ;; *) parent=./$parent ;; esac
base=$(CDPATH= cd -P "$parent" && pwd -P)
case "$base" in *:*|*';'*) echo "unsupported separator in application directory" >&2; exit 126 ;; esac
program="$base/${0##*/}.bin"
"#;
    if runtime {
        format!(
            "{start}{}",
            r#"if [ -z "${SSL_CERT_FILE+x}" ]; then
    export SSL_CERT_FILE="$base/lib/ca-certificates.crt"
fi
exec "$base/ld-linux-x86-64.so.2" --inhibit-cache --library-path "$base/lib" "$program" "$@"
"#
        )
    } else {
        format!(
            "{start}{}",
            r#"export LD_LIBRARY_PATH="$base/lib"
exec "$program" "$@"
"#
        )
    }
}

fn automatic(kit: &Path, provided: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    for dir in [
        "backend/native",
        "backend/lib",
        "backend/lib/rustlib/x86_64-unknown-linux-gnu/lib",
    ] {
        for item in fs::read_dir(kit.join(dir)).map_err(error)? {
            let entry = item.map_err(error)?;
            let name = text(&entry.file_name())?.to_owned();
            if !entry.file_type().map_err(error)?.is_file() {
                continue;
            }
            #[cfg(rv_scanner)]
            let selected = super::scanner::rv_bundle_automatic(dir == "backend/native", name.clone());
            #[cfg(not(rv_scanner))]
            let selected = (dir == "backend/native" && name.contains(".so."))
                || name == "librustv_sdk.so"
                || (name.starts_with("libstd-") && name.ends_with(".so"));
            if selected {
                if provided.insert(name.clone(), entry.path()).is_some() {
                    return Err(format!("duplicate SDK library {name}"));
                }
            }
        }
    }
    Ok(())
}

fn program(work: &Path, source: &Path, locked: bool, optimize: bool) -> Result<PathBuf> {
    let output = work.join(format!("application{}", env::consts::EXE_SUFFIX));
    let mut args = vec![OsString::from("build")];
    if optimize {
        args.push("-O".into());
    }
    if locked {
        args.push("--locked".into());
    }
    args.extend([
        source.as_os_str().to_owned(),
        "-o".into(),
        output.clone().into_os_string(),
    ]);
    #[cfg(portable_sdk)]
    let (args, options) = super::targets::Options::parse(args)?;
    super::compile_command(
        args,
        None,
        None,
        #[cfg(portable_sdk)]
        options,
        true,
    )?;
    Ok(output)
}

// io.stage uses private permissions for files under construction.
fn readable(_path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(_path, fs::Permissions::from_mode(0o644)).map_err(error)?;
    }
    Ok(())
}

fn absent(output: &Path) -> Result<()> {
    match output.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(error(e)),
        Ok(_) => Err(format!("destination already exists: {}", output.display())),
    }
}

pub(super) fn run(options: &[OsString]) -> Result<()> {
    #[cfg(rv_scanner)]
    let (output, existing, libraries, notices, host, locked, optimize, args) = {
        use super::scanner::{rv_bundle_arguments, RvList};
        let Some(plan) = rv_bundle_arguments(
            super::launch::option_words(options), USAGE.into(), cfg!(windows),
            |i| options[i as usize].is_empty(),
            |i| absent(Path::new(&options[i as usize])),
            |i| {
                let name = text(&options[i as usize])?;
                component(name)?;
                Ok(name.to_owned())
            },
        )? else {
            println!("{USAGE}");
            return Ok(());
        };
        let path = |i: u64| PathBuf::from(&options[i as usize]);
        let paths = |indices: RvList<u64>| indices.into_vec().into_iter().map(path).collect::<Vec<_>>();
        let args = plan.p_project.into_vec().into_iter().map(|i| options[i as usize].clone()).collect::<Vec<_>>();
        (path(plan.p_output), plan.p_executable.map(path), paths(plan.p_libraries), paths(plan.p_notices),
         plan.p_hosts.into_vec(), plan.p_locked, plan.p_optimize, args)
    };
    #[cfg(not(rv_scanner))]
    let (output, existing, libraries, notices, host, locked, optimize, args) = {
        use super::{launch::option, watch::take};
        if options.iter().any(|arg| arg == "--help" || arg == "-h") {
            println!("{USAGE}");
            return Ok(());
        }
        let mut args = options.to_vec();
        let output = PathBuf::from(option(&mut args, "-o")?.ok_or(USAGE)?);
        absent(&output)?;
        let existing = option(&mut args, "--executable")?.map(PathBuf::from);
        let libraries = many(&mut args, "--library")?;
        let notices = many(&mut args, "--notice")?;
        let mut host = Vec::new();
        for file in many(&mut args, "--host-library")? {
            let name = text(file.as_os_str())?;
            component(name)?;
            host.push(if cfg!(windows) {
                name.to_ascii_lowercase()
            } else {
                name.to_owned()
            });
        }
        let locked = take(&mut args, "--locked");
        let optimize = take(&mut args, "-O");
        if args.len() > 1
            || args.iter().any(|s| s.to_string_lossy().starts_with('-'))
            || (existing.is_some() && optimize)
        {
            return Err(USAGE.into());
        }
        (output, existing, libraries, notices, host, locked, optimize, args)
    };
    let archive = output
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("zip"));
    let project = if existing.is_some() && args.is_empty() {
        None
    } else {
        workspace::resolve(&args)?
    };
    if locked {
        super::lockfile::verify(project.as_ref().ok_or("--locked requires a project")?)?;
    }
    let (name, source) = if let Some(project) = &project {
        (project.name.clone(), project.root.clone())
    } else {
        let file = match (existing.as_ref(), args.as_slice()) {
            (Some(file), []) => file.clone(),
            (None, [file]) if Path::new(file).extension().is_some_and(|p| p == "rv") => {
                PathBuf::from(file)
            }
            _ => return Err(USAGE.into()),
        };
        (text(file.file_stem().ok_or(USAGE)?)?.to_owned(), file)
    };
    let entry = format!("{name}{}", env::consts::EXE_SUFFIX);
    component(&entry)?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = Work::new(parent)?;
    let mut stage = Stage::new(work.0.join("payload"))?;
    let (assets, packages) = match project.as_ref() {
        Some(p) => stage.project(p)?,
        None => (vec![], vec![name]),
    };
    for path in notices {
        let relative = Path::new("notices/extra").join(path.file_name().ok_or(USAGE)?);
        stage.copy(&path, &relative, false)?;
    }
    let kit = driver_path()?
        .parent()
        .ok_or("missing SDK folder")?
        .to_owned();
    let runtime = cfg!(all(target_os = "linux", not(portable_sdk)))
        && existing.is_none()
        && kit.join("backend").is_dir();
    let mut provided = BTreeMap::new();
    if runtime {
        automatic(&kit, &mut provided)?;
    }
    let mut extra = vec![];
    let mut sizes = vec![stage.size];
    let inputs = work.0.join("inputs");
    fs::create_dir(&inputs).map_err(error)?;
    for path in libraries {
        let name = text(path.file_name().ok_or(USAGE)?)?.to_owned();
        component(&name)?;
        let file = inputs.join(&name);
        if provided.insert(name.clone(), file.clone()).is_some() || file.exists() {
            return Err(format!("duplicate library {name}"));
        }
        let input = regular(&path)?;
        sizes.push(input.copy_to(&file).map_err(error)?);
        extra.push(name);
    }
    let executable = match existing {
        Some(path) => {
            let input = regular(&path)?;
            let exe = work.0.join("prebuilt");
            input.copy_to(&exe).map_err(error)?;
            exe
        }
        None => program(&work.0, &source, locked, optimize)?,
    };
    sizes.push(regular(&executable)?.size);
    let helper = tool(&work.0, runtime, sizes)?;
    #[cfg(rv_scanner)]
    let request = {
        use super::scanner::{rv_bundle_request, rv_BundleRequest, RvList};
        let candidates = provided
            .iter()
            .map(|(name, file)| Ok((name.clone(), text(file.as_os_str())?.to_owned())))
            .collect::<Result<Vec<_>>>()?;
        rv_bundle_request(rv_BundleRequest(
            env::consts::OS.into(), env::consts::ARCH.into(), entry.clone(),
            text(executable.as_os_str())?.to_owned(), runtime, RvList::new(candidates),
            RvList::new(extra), RvList::new(host), RvList::new(assets), RvList::new(packages),
        ))
    };
    #[cfg(not(rv_scanner))]
    let request = {
        let candidates = provided
            .iter()
            .map(|(name, file)| {
                Ok(format!(
                    "{}:{}",
                    quote(name),
                    quote(text(file.as_os_str())?)
                ))
            })
            .collect::<Result<Vec<_>>>()?
            .join(",");
        format!(
            r#"{{"platform":{},"architecture":{},"entry":{},"program":{},"runtime":{runtime},"provided":{{{candidates}}},"extra":{},"host":{},"assets":{},"packages":{}}}"#,
            quote(env::consts::OS),
            quote(env::consts::ARCH),
            quote(&entry),
            quote(text(executable.as_os_str())?),
            list(extra),
            list(host),
            list(assets),
            list(packages)
        )
    };
    let manifest = work.0.join("request.json");
    fs::write(&manifest, request).map_err(error)?;
    let report = invoke(&helper, &[&manifest])?;
    let data = json::parse(&report)?;
    // Validate both lists before a directory rename or ZIP hard link
    // makes the application visible to its caller.
    #[cfg(rv_scanner)]
    let (launcher_needed, program, libraries, needs) = {
        let plan = super::scanner::rv_bundle_layout(
            data, entry.clone(), cfg!(target_os = "linux"), cfg!(windows),
            runtime, LOADER.into(), |name| provided.contains_key(&name),
        )?;
        (plan.p_launcher, plan.p_program, plan.p_libraries.into_vec(), plan.p_host.into_vec())
    };
    #[cfg(not(rv_scanner))]
    let (launcher_needed, program, libraries, needs) = {
        let names = |field: &str| {
            data.field(field)?.list()?.iter().map(json::Value::text).collect::<Result<Vec<_>>>()
        };
        let files = names("bundled")?;
        if runtime && !files.contains(&LOADER) {
            return Err("missing bundled Linux loader".into());
        }
        let launch = cfg!(target_os = "linux") && !files.is_empty();
        let program = if launch { format!("{entry}.bin") } else { entry.clone() };
        let mut libraries = Vec::new();
        for name in files {
            if !provided.contains_key(name) {
                return Err("missing application library".into());
            }
            let root = cfg!(windows) || (runtime && name == LOADER);
            let relative = if root { name.to_owned() } else { format!("lib/{name}") };
            libraries.push((name.to_owned(), relative));
        }
        (launch, program, libraries, names("host")?)
    };
    if launcher_needed {
        stage.write(&entry, launcher(runtime).as_bytes(), true)?;
    }
    stage.copy(&executable, Path::new(&program), true)?;
    if runtime {
        stage.copy(
            &kit.join("backend/ca-certificates.crt"),
            Path::new("lib/ca-certificates.crt"),
            false,
        )?;
    }
    for (name, relative) in libraries {
        stage.copy(&provided[&name], Path::new(&relative), true)?;
    }
    stage.sdk_notices(&kit)?;
    stage.write("dependencies.json", &report, false)?;
    #[cfg(rv_scanner)]
    let contents = {
        use super::scanner::{rv_bundle_contents, RvList};
        rv_bundle_contents(
            RvList::new(stage.files.into_iter().collect()),
            RvList::new(stage.executable.into_iter().collect()),
        )
    };
    #[cfg(not(rv_scanner))]
    let contents = format!(
        r#"{{"files":{},"executable":{}}}"#,
        list(&stage.files),
        list(&stage.executable)
    );
    fs::write(&manifest, contents).map_err(error)?;
    if archive {
        let zip = work.0.join("application.zip");
        invoke(&helper, &[&manifest, &stage.root, &zip])?;
        readable(&zip)?;
        fs::hard_link(zip, &output).map_err(error)?;
    } else {
        invoke(&helper, &[&manifest, &stage.root])?;
        readable(&stage.root.join("SHA256SUMS"))?;
        absent(&output)?;
        fs::rename(&stage.root, &output).map_err(error)?;
    }
    println!("Packaged {entry} in {}", output.display());
    if !needs.is_empty() {
        println!("Host requirements: {}", needs.join(", "));
    }
    Ok(())
}
