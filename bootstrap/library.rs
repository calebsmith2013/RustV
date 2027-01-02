// SPDX-License-Identifier: GPL-3.0-only
//! Relocatable, local RustV libraries. The compiler owns source selection
//! and lock validation. Both drivers use the RustV ZIP reader and writer.
#[cfg(rv_prebuilt)]
#[path = "library_files.rs"]
mod files;

use super::{
    assets, frontend,
    json::quote,
    launch::Work,
    lockfile, tokens,
    workspace::{self, Project, Unit},
    Result,
};
#[cfg(not(rv_scanner))]
use super::{launch::option, watch::take};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
#[cfg(not(rv_prebuilt))]
use std::process::Command;

pub(super) const USAGE: &str = "rustv library export [--locked] [PROJECT] -o FILE.zip
  rustv library verify FILE.zip [--sha256 HASH]
  rustv library import FILE.zip [--sha256 HASH] [--as KEY] [--replace] [PROJECT]";
const MANIFEST: &str = "RustV.toml";

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[cfg(not(rv_prebuilt))]
fn helper(args: &[&OsStr]) -> Result<String> {
    let tool =
        super::driver_path()?.with_file_name(format!("rustv-import{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(tool)
        .arg("--archive")
        .args(args)
        .output()
        .map_err(error)?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    String::from_utf8(out.stdout).map_err(error)
}

fn version(unit: &Unit) -> Result<&str> {
    let text = unit.resources.version.as_deref().unwrap_or("");
    #[cfg(rv_scanner)]
    let valid = super::scanner::rv_library_version(text.into());
    #[cfg(not(rv_scanner))]
    let valid = seed_version(text);
    if !valid {
        return Err(
            "set a package.version such as \"1.2.3\" in RustV.toml before sharing a library".into(),
        );
    }
    Ok(text)
}

#[cfg(not(rv_scanner))]
fn seed_version(text: &str) -> bool {
    let numeric = |n: &str| {
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'))
    };
    let label = |s: &str| {
        s.split('.')
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    };
    let (release, build) = text
        .split_once('+')
        .map_or((text, None), |(r, b)| (r, Some(b)));
    let (core, pre) = release
        .split_once('-')
        .map_or((release, None), |(r, p)| (r, Some(p)));
    text.len() <= 80
        && core.split('.').count() == 3
        && core.split('.').all(numeric)
        && pre.is_none_or(label)
        && build.is_none_or(label)
}

fn portable(path: &Path) -> Result<String> {
    let name = path
        .to_str()
        .ok_or("expected a UTF-8 library path")?
        .replace(std::path::MAIN_SEPARATOR, "/");
    if !super::web::portable(&name) || name.split('/').any(|s| matches!(s, "." | "..")) {
        return Err(format!("expected a portable library path, got {name:?}"));
    }
    Ok(name)
}

fn source_names(unit: &Unit) -> Result<Vec<PathBuf>> {
    unit.files
        .iter()
        .map(|file| {
            let path = file.canonicalize().map_err(error)?;
            Ok(path.strip_prefix(&unit.root).map_err(error)?.to_owned())
        })
        .collect()
}

pub(super) fn notices(unit: &Unit) -> Result<BTreeSet<PathBuf>> {
    let mut files: BTreeSet<_> = unit.resources.licenses.iter().cloned().collect();
    for file in fs::read_dir(&unit.root).map_err(error)? {
        let file = file.map_err(error)?;
        let name = file.file_name();
        #[cfg(rv_scanner)]
        let notice = super::scanner::rv_library_notice(name.to_string_lossy().into_owned());
        #[cfg(not(rv_scanner))]
        let notice = matches!(
            name.to_string_lossy().to_ascii_uppercase().split(['.', '-']).next(),
            Some("COPYING" | "LICENSE" | "LICENCE" | "NOTICE" | "UNLICENSE" | "COPYRIGHT")
        );
        if notice && file.file_type().map_err(error)?.is_file() {
            files.insert(name.into());
        }
    }
    Ok(files)
}

fn resources(unit: &Unit, files: &[PathBuf]) -> Result<BTreeSet<PathBuf>> {
    let mut names = unit
        .resources
        .assets
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    for name in files {
        let mut text = String::new();
        unit.open_resource(name)?.read_to_string(&mut text).map_err(error)?;
        if text.contains("embed_") {
            let words = tokens(&text, &mut vec![])?;
            for asset in assets::embedded_paths(words) {
                names.insert(name.parent().unwrap().join(asset));
            }
        }
    }
    Ok(names)
}

#[cfg(rv_scanner)]
fn names<'a>(values: impl IntoIterator<Item = &'a PathBuf>) -> Result<super::scanner::RvList<String>> {
    let items = values.into_iter().map(|p| portable(p)).collect::<Result<_>>()?;
    Ok(super::scanner::RvList::new(items))
}

#[cfg(not(rv_scanner))]
fn names<'a>(values: impl IntoIterator<Item = &'a PathBuf>) -> Result<String> {
    let items = values
        .into_iter()
        .map(|p| portable(p).map(|s| quote(&s)))
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("[{}]", items.join(", ")))
}

fn copy_resource(unit: &Unit, relative: &Path, output: &mut impl Write, limit: u64) -> Result<u64> {
    let mut input = unit.open_resource(relative)?.take(limit + 1);
    std::io::copy(&mut input, output).map_err(error)
}

fn stage(project: &Project, payload: &Path) -> Result<Vec<String>> {
    let mut entries = vec![format!("package/{}", lockfile::NAME)];
    let root = project.root.canonicalize().map_err(error)?;
    version(&project.units[&root])?;
    #[cfg(rv_scanner)]
    let labels: BTreeMap<_, _> = {
        let routes = project.units.iter().map(|(id, unit)| {
            (id != &root).then(|| project.packages.owner(&unit.files[0]).to_owned())
        }).collect();
        let labels = super::scanner::rv_library_labels(super::scanner::RvList::new(routes));
        project.units.keys().cloned().zip(labels.into_vec()).collect()
    };
    #[cfg(not(rv_scanner))]
    let labels = {
        let mut ordered = project.units.iter().filter(|(id, _)| **id != root).collect::<Vec<_>>();
        ordered.sort_by_key(|(_, u)| project.packages.owner(&u.files[0]));
        let mut labels = BTreeMap::from([(root, "package".to_owned())]);
        for (i, (id, _)) in ordered.into_iter().enumerate() {
            labels.insert(id.clone(), format!("dep-{:04}", i + 1));
        }
        labels
    };
    let mut remaining = 128u64 << 20;
    for (id, unit) in &project.units {
        let dir = payload.join(&labels[id]);
        fs::create_dir(&dir).map_err(error)?;
        let files = source_names(unit)?;
        let assets = resources(unit, &files)?;
        let licenses = notices(unit)?;
        if licenses.is_empty() {
            eprintln!(
                "warning: {} has no license file. Review redistribution rights before sharing.",
                unit.name
            );
        }
        #[cfg(rv_scanner)]
        let manifest = {
            use super::scanner::{rv_library_manifest, rv_LibraryPlan, RvList};
            let edges = project.edges.get(id).into_iter().flatten()
                .map(|(name, target)| (name.clone(), labels[target].clone())).collect();
            let plan = rv_LibraryPlan(
                unit.name.clone(), unit.resources.version.clone(), portable(&files[0])?,
                names(&files[1..])?, names(&assets)?, names(&licenses)?, RvList::new(edges),
            );
            rv_library_manifest(plan, |s| quote(&s))
        };
        #[cfg(not(rv_scanner))]
        let manifest = {
            let mut manifest = format!("[package]\nname = {}\n", quote(&unit.name));
            if let Some(v) = &unit.resources.version {
                manifest.push_str(&format!("version = {}\n", quote(v)));
            }
            manifest.push_str(&format!(
                "entry = {}\nsources = {}\nassets = {}\nlicenses = {}\n",
                quote(&portable(&files[0])?),
                names(&files[1..])?,
                names(&assets)?,
                names(&licenses)?
            ));
            if let Some(edges) = project.edges.get(id) {
                manifest.push_str("\n[dependencies]\n");
                for (key, target) in edges {
                    manifest.push_str(&format!("{} = \"../{}\"\n", quote(key), labels[target]));
                }
            }
            manifest
        };
        fs::write(dir.join(MANIFEST), manifest).map_err(error)?;
        entries.push(format!("{}/{MANIFEST}", labels[id]));
        let selected = files
            .iter()
            .chain(&assets)
            .chain(&licenses)
            .collect::<BTreeSet<_>>();
        for relative in selected {
            let dest = dir.join(relative);
            entries.push(format!("{}/{}", labels[id], portable(relative)?));
            if relative == Path::new(lockfile::NAME) || dest.exists() {
                return Err(format!("conflicting library file {}", relative.display()));
            }
            fs::create_dir_all(dest.parent().unwrap()).map_err(error)?;
            let mut out = fs::File::create_new(&dest).map_err(error)?;
            let size = copy_resource(unit, relative, &mut out, remaining)?;
            remaining = remaining
                .checked_sub(size)
                .ok_or("library contents exceed 128 MiB")?;
        }
    }
    let staged = Project::load(&payload.join("package"))?;
    fs::write(
        staged.root.join(lockfile::NAME),
        lockfile::contents(&staged)?,
    )
    .map_err(error)?;
    check(&staged)?;
    Ok(entries)
}

fn check(project: &Project) -> Result<()> {
    let paths = project
        .files
        .iter()
        .map(|p| p.as_os_str().to_owned())
        .collect::<Vec<_>>();
    let mut libraries = frontend::options(true);
    libraries.ownership = project.packages.clone();
    let sources = frontend::load(&paths, None, &mut libraries.assets, Some(project))?;
    super::compile_sources(&sources, &mut libraries)?;
    if libraries.has_main {
        return Err("a library cannot include an application entry point. Select library sources in RustV.toml".into());
    }
    Ok(())
}

fn export(file: PathBuf, args: Vec<OsString>) -> Result<()> {
    let project = workspace::resolve(&args)?.ok_or(USAGE)?;
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = Work::new(parent)?;
    let payload = work.0.join("contents");
    fs::create_dir(&payload).map_err(error)?;
    let entries = stage(&project, &payload)?;
    #[cfg(not(rv_prebuilt))]
    drop(entries);
    let output = work.0.join("library.zip");
    #[cfg(rv_prebuilt)]
    let digest = files::pack(&payload, entries, &output)?;
    #[cfg(not(rv_prebuilt))]
    let digest = helper(&[OsStr::new("pack"), payload.as_os_str(), output.as_os_str()])?;
    fs::hard_link(&output, &file).map_err(|e| format!("cannot create {}: {e}", file.display()))?;
    let id = project.root.canonicalize().map_err(error)?;
    println!(
        "Exported {} {} to {}\nSHA256 {}",
        project.name,
        version(&project.units[&id])?,
        file.display(),
        digest.trim()
    );
    Ok(())
}

fn verified(input: &Path, payload: &Path, pin: Option<&OsStr>) -> Result<(String, String, String)> {
    #[cfg(rv_prebuilt)]
    let digest = {
        let pin = pin.map(|s| s.to_str().ok_or("expected UTF-8 archive option")).transpose()?;
        files::unpack(input, payload, pin)?
    };
    #[cfg(not(rv_prebuilt))]
    let digest = {
        let mut command = vec![OsStr::new("unpack"), input.as_os_str(), payload.as_os_str()];
        command.extend(pin);
        helper(&command)?
    };
    let base = payload.canonicalize().map_err(error)?;
    let project = Project::load(&base.join("package"))?;
    let mut expected = BTreeSet::from([String::from("package/RustV.lock")]);
    for (id, unit) in &project.units {
        let prefix = id
            .strip_prefix(&base)
            .map_err(|_| "external library dependency")?;
        if !id.is_dir() || prefix.components().count() != 1 || !id.join(MANIFEST).is_file() {
            return Err("incomplete archived dependency".into());
        }
        expected.insert(portable(&prefix.join(MANIFEST))?);
        let sources = source_names(unit)?;
        let assets = resources(unit, &sources)?;
        for name in sources
            .iter()
            .chain(&assets)
            .chain(&unit.resources.licenses)
        {
            unit.resource(name)?;
            expected.insert(portable(&prefix.join(name))?);
        }
    }
    let sums = fs::read_to_string(payload.join("SHA256SUMS")).map_err(error)?;
    #[cfg(rv_scanner)]
    let selected = super::scanner::rv_library_inventory(
        sums, super::scanner::RvList::new(expected.into_iter().collect()),
    );
    #[cfg(not(rv_scanner))]
    let selected = sums
        .lines()
        .filter_map(|line| line.split_once("  ").map(|(_, name)| name))
        .eq(expected.iter().map(String::as_str));
    if !selected {
        return Err("library contents differ from selected package files".into());
    }
    lockfile::verify(&project)?;
    check(&project)?;
    let version = version(&project.units[&base.join("package")])?.to_owned();
    Ok((project.name, version, digest.trim().to_owned()))
}

fn manifest(path: &Path) -> Result<Option<Vec<u8>>> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(meta) if meta.is_file() && meta.len() <= 65536 => {
            fs::read(path).map(Some).map_err(error)
        }
        _ => Err(format!(
            "expected a regular manifest under 64 KiB at {}",
            path.display()
        )),
    }
}

// The selected tree is a fresh extraction of the verified archive. Only
// its portable names can enter the walk. Consult the destination one level
// at a time and reject extra entries without listing an entire large tree.
fn identical(dir: &Path, selected: &Path) -> Result<bool> {
    let entries = |parent: &str| -> Result<Vec<(String, bool)>> {
        fs::read_dir(selected.join(parent)).map_err(error)?.map(|entry| {
            let entry = entry.map_err(error)?;
            let name = entry.file_name().into_string().map_err(|_| "invalid library file name")?;
            Ok((name, entry.file_type().map_err(error)?.is_dir()))
        }).collect()
    };
    let directory = |parent: &str, count: usize| -> Result<bool> {
        // Appending an empty component can make symlink_metadata follow
        // the final symlink on Unix. Preserve the original root path.
        let path = if parent.is_empty() { dir.to_owned() } else { dir.join(parent) };
        if !path.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
            return Ok(false);
        }
        let mut found = 0;
        for entry in fs::read_dir(path).map_err(error)? {
            entry.map_err(error)?;
            found += 1;
            if found > count { return Ok(false); }
        }
        Ok(found == count)
    };
    let mut buffers = super::launch::FileComparison::default();
    let mut same = |name: &str| -> Result<bool> {
        let file = dir.join(name);
        let source = selected.join(name);
        let Ok(meta) = file.symlink_metadata() else { return Ok(false) };
        if !meta.is_file() || meta.len() != source.metadata().map_err(error)?.len() {
            return Ok(false);
        }
        buffers.equal(fs::File::open(source).map_err(error)?, fs::File::open(file).map_err(error)?)
            .map_err(error)
    };
    #[cfg(rv_scanner)]
    {
        super::scanner::rv_library_reusable(
            |parent| entries(&parent).map(super::scanner::RvList::new),
            |parent, count| directory(&parent, count as usize),
            |name| same(&name),
        )
    }
    #[cfg(not(rv_scanner))]
    {
        let mut pending = vec![String::new()];
        while let Some(parent) = pending.pop() {
            let children = entries(&parent)?;
            if !directory(&parent, children.len())? { return Ok(false); }
            for (name, folder) in children {
                let path = if parent.is_empty() { name } else { format!("{parent}/{name}") };
                if folder {
                    pending.push(path);
                } else if !same(&path)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

fn install(
    project: Project,
    input: &Path,
    pin: Option<&OsStr>,
    alias: Option<OsString>,
    replace: bool,
) -> Result<()> {
    let root = project.root.canonicalize().map_err(error)?;
    if root.join(lockfile::NAME).try_exists().map_err(error)? {
        lockfile::verify(&project)?;
    }
    let work = Work::new(&root)?;
    let payload = work.0.join("contents");
    let (name, version, digest) = verified(input, &payload, pin)?;
    let key = alias.unwrap_or_else(|| name.clone().into());
    let folder = format!("{name}-{version}");
    let target = format!("vendor/{folder}/package");
    let path = root.join(MANIFEST);
    let original = manifest(&path)?;
    let backup = work.0.join("original.toml");
    fs::write(&backup, original.as_deref().unwrap_or_default()).map_err(error)?;
    #[cfg(rv_prebuilt)]
    let updated = super::scanner::attach_dependency(
        original.as_deref().unwrap_or_default(), &key, target, replace,
    )?;
    #[cfg(not(rv_prebuilt))]
    let updated = {
        let mut command = vec![
            OsStr::new("attach"),
            backup.as_os_str(),
            key.as_os_str(),
            OsStr::new(&target),
        ];
        if replace {
            command.push(OsStr::new("--replace"));
        }
        helper(&command)?
    };
    let candidate = work.0.join(MANIFEST);
    fs::write(&candidate, &updated).map_err(error)?;
    let vendor = root.join("vendor");
    let created = match fs::create_dir(&vendor) {
        Ok(()) => true,
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && vendor.symlink_metadata().is_ok_and(|m| m.is_dir()) =>
        {
            false
        }
        Err(e) => return Err(format!("cannot create a local vendor directory: {e}")),
    };
    let dest = vendor.join(&folder);
    #[cfg(rv_scanner)]
    {
        use super::scanner::rv_LibraryEdit as Edit;
        let mut lock = None;
        super::scanner::rv_library_install(
            dest.display().to_string(), dest.symlink_metadata().is_ok(),
            original.is_some(), created,
            |step| {
                match step {
                    Edit::v_Compare => return identical(&dest, &payload),
                    Edit::v_Install => fs::rename(&payload, &dest).map_err(error)?,
                    Edit::v_Stage => {
                        let next = Project::with_manifest(&root, Some(&candidate))?;
                        lock = Some(lockfile::Prepared::stage(&next)?);
                    }
                    Edit::v_Original => return Ok(manifest(&path)? == original),
                    Edit::v_Replace => fs::rename(&candidate, &path).map_err(error)?,
                    Edit::v_Create => fs::hard_link(&candidate, &path).map_err(error)?,
                    Edit::v_Publish => lock.take().ok_or("missing staged dependency lock")?.publish()?,
                    Edit::v_Updated => return Ok(manifest(&path)?.as_deref() == Some(updated.as_bytes())),
                    Edit::v_Restore => fs::rename(&backup, &path).map_err(error)?,
                    Edit::v_Remove => fs::remove_file(&path).map_err(error)?,
                    Edit::v_Undo => fs::rename(&dest, &payload).map_err(error)?,
                    Edit::v_Cleanup => fs::remove_dir(&vendor).map_err(error)?,
                }
                Ok(true)
            },
        )?;
    }
    #[cfg(not(rv_scanner))]
    {
        let mut moved = false;
        let result = (|| -> Result<()> {
            if dest.symlink_metadata().is_ok() {
                if !identical(&dest, &payload)? {
                    return Err(format!(
                        "{} already exists with different contents",
                        dest.display()
                    ));
                }
            } else {
                fs::rename(&payload, &dest).map_err(error)?;
                moved = true;
            }
            let next = Project::with_manifest(&root, Some(&candidate))?;
            let lock = lockfile::Prepared::stage(&next)?;
            if manifest(&path)? != original {
                return Err("project manifest changed during import".into());
            }
            if original.is_some() {
                fs::rename(&candidate, &path).map_err(error)?;
            } else {
                fs::hard_link(&candidate, &path).map_err(error)?;
            }
            if let Err(e) = lock.publish() {
                if manifest(&path)?.as_deref() == Some(updated.as_bytes()) {
                    if original.is_some() {
                        fs::rename(&backup, &path).map_err(error)?;
                    } else {
                        fs::remove_file(&path).map_err(error)?;
                    }
                }
                return Err(e);
            }
            Ok(())
        })();
        if result.is_err() {
            if moved && manifest(&path)? == original {
                fs::rename(&dest, &payload).map_err(error)?;
            }
            if created {
                let _ = fs::remove_dir(&vendor);
            }
        }
        result?;
    }
    println!(
        "Imported {name} {version} as {} into {}\nSHA256 {digest}",
        key.to_string_lossy(),
        root.display()
    );
    Ok(())
}

fn verify(file: &Path, pin: Option<&OsStr>) -> Result<()> {
    let work = Work::new(&std::env::temp_dir())?;
    let (name, version, digest) = verified(
        file,
        &work.0.join("contents"),
        pin,
    )?;
    println!("Verified {name} {version}\nSHA256 {digest}");
    Ok(())
}

#[cfg(rv_scanner)]
pub(super) fn run(args: &[OsString]) -> Result<()> {
    use super::scanner::{rv_LibraryCommand as Plan, RvList};
    let (command, rest) = args.split_first().ok_or(USAGE)?;
    let operands = |items: RvList<u64>| {
        items.into_vec().into_iter().map(|i| rest[i as usize].clone()).collect::<Vec<_>>()
    };
    let pin = |i: u64| rest[i as usize].as_os_str();
    match super::scanner::rv_library_arguments(
        command.to_str().unwrap_or_default().into(), super::launch::option_words(rest),
        USAGE.into(), |i| Path::new(&rest[i as usize]).extension() == Some(OsStr::new("zip")),
    )? {
        Plan::v_Export(file, args) => export(PathBuf::from(&rest[file as usize]), operands(args)),
        Plan::v_Verify(file, hash) => verify(Path::new(&rest[file as usize]), hash.map(pin)),
        Plan::v_Import(file, hash, key, replace, args) => {
            let project = workspace::resolve(&operands(args))?.ok_or(USAGE)?;
            install(project, Path::new(&rest[file as usize]), hash.map(pin),
                    key.map(|i| rest[i as usize].clone()), replace)
        }
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn run(args: &[OsString]) -> Result<()> {
    let (command, rest) = args.split_first().ok_or(USAGE)?;
    let mut args = rest.to_vec();
    if command == "export" {
        let file = PathBuf::from(option(&mut args, "-o")?.ok_or(USAGE)?);
        if file.extension().is_none_or(|s| s != "zip") {
            return Err("choose a .zip output file".into());
        }
        return export(file, args);
    }
    let pin = option(&mut args, "--sha256")?;
    if command == "verify" && args.len() == 1 {
        return verify(Path::new(&args[0]), pin.as_deref());
    }
    if command == "import" {
        let key = option(&mut args, "--as")?;
        let replace = take(&mut args, "--replace");
        let (file, project) = args.split_first().ok_or(USAGE)?;
        let project = workspace::resolve(project)?.ok_or(USAGE)?;
        return install(project, Path::new(file), pin.as_deref(), key, replace);
    }
    Err(USAGE.into())
}

#[cfg(all(test, unix))]
mod scoped_tests {
    use super::{copy_resource, error};
    use crate::workspace::Unit;
    use std::{fs, path::Path};

    #[test]
    fn library_payload_cannot_copy_from_swapped_ancestor() -> Result<(), String> {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("rustv-library-scope-{}", std::process::id()));
        fs::create_dir(&base).map_err(error)?;
        let result = (|| {
            let package = base.join("package");
            let outside = base.join("outside");
            fs::create_dir_all(package.join("assets")).map_err(error)?;
            fs::create_dir(&outside).map_err(error)?;
            fs::write(package.join("assets/data"), b"public").map_err(error)?;
            fs::write(outside.join("data"), b"secret").map_err(error)?;
            let unit = Unit::for_resource_test(&package)?;
            let mut bytes = Vec::new();
            copy_resource(&unit, Path::new("assets/data"), &mut bytes, 128 << 20)?;
            assert_eq!(bytes, b"public");
            fs::rename(package.join("assets"), package.join("saved")).map_err(error)?;
            symlink(&outside, package.join("assets")).map_err(error)?;
            bytes.clear();
            assert!(copy_resource(&unit, Path::new("assets/data"), &mut bytes, 128 << 20).is_err());
            assert!(bytes.is_empty());
            Ok(())
        })();
        fs::remove_dir_all(&base).map_err(error)?;
        result
    }
}
