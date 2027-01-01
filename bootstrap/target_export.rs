// SPDX-License-Identifier: GPL-3.0-only
//! Export prebuilt packs for use with a matching native driver. Keep
//! rustc, LLD, the import tool and host executables in the original kit.
use super::{installed_packs, read, target_sysroot, Pack, Result, Work};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(super) const USAGE: &str = "rustv1 targets --export DIR [--target TRIPLE ...]";

pub(super) fn libraries(root: &Path, target: &str) -> Result<PathBuf> {
    let lib = root.join("lib/rustlib").join(target).join("lib");
    let entries = fs::read_dir(&lib)
        .map_err(|e| format!("missing target standard library in {}: {e}", lib.display()))?;
    for entry in entries {
        let file = entry.map_err(|e| e.to_string())?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        #[cfg(rv_scanner)]
        let standard = crate::scanner::rv_sdk_export_standard(name.into_owned());
        #[cfg(not(rv_scanner))]
        let standard = name.starts_with("libstd-") && name.ends_with(".rlib");
        if standard && file.path().is_file() {
            return Ok(lib);
        }
    }
    Err(format!(
        "missing target standard library in {}",
        lib.display()
    ))
}

// Keep OS paths opaque to the scanner. It only needs the display name
// of a rejected entry or the filename of a top-level pack candidate.
#[cfg(rv_scanner)]
fn copy_tree(source: &Path, dest: &Path, selected: bool) -> io::Result<()> {
    use crate::scanner::{rv_sdk_export_tree, rv_SdkExportKind as Kind};
    use std::sync::Arc;
    let root = Arc::new((source.to_owned(), dest.to_owned()));
    let mut entries: Option<fs::ReadDir> = None;
    let message = |e: io::Error| e.to_string();
    rv_sdk_export_tree(
        root, selected,
        |item| {
            let kind = item.0.symlink_metadata().map_err(message)?.file_type();
            Ok(if kind.is_file() { Kind::v_File }
                else if kind.is_dir() { Kind::v_Directory }
                else { Kind::v_Other(item.0.display().to_string()) })
        },
        |item, folder| {
            if folder { fs::create_dir_all(&item.1).map_err(message) }
            else { fs::copy(&item.0, &item.1).map(|_| ()).map_err(message) }
        },
        |parent, filtered| {
            if entries.is_none() {
                entries = Some(fs::read_dir(&parent.0).map_err(message)?);
            }
            let Some(entry) = entries.as_mut().and_then(Iterator::next) else {
                entries = None;
                return Ok(None);
            };
            let file = entry.map_err(message)?;
            let leaf = file.file_name();
            let name = if filtered { leaf.to_string_lossy().into_owned() } else { String::new() };
            Ok(Some((Arc::new((file.path(), parent.1.join(leaf))), name)))
        },
    ).map_err(io::Error::other)
}

#[cfg(rv_scanner)]
fn copy(source: &Path, dest: &Path) -> io::Result<()> {
    copy_tree(source, dest, false)
}

#[cfg(not(rv_scanner))]
fn copy(source: &Path, dest: &Path) -> io::Result<()> {
    let kind = source.symlink_metadata()?.file_type();
    if kind.is_file() {
        fs::copy(source, dest)?;
    } else if kind.is_dir() {
        fs::create_dir_all(dest)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy(&entry.path(), &dest.join(entry.file_name()))?;
        }
    } else {
        return Err(io::Error::other(format!(
            "expected a regular SDK file: {}",
            source.display()
        )));
    }
    Ok(())
}

fn copy_pack(pack: &Pack, rust: &Path, out: &Path) -> Result<()> {
    let manifest = read(&pack.lib.join("sdk.version"))?;
    if !crate::platform_runtime::profile(&manifest).exportable {
        return Err(format!(
            "{} needs a kit built with --prebuilt-runtime",
            pack.target
        ));
    }
    crate::platform_runtime::verify(&pack.lib, &pack.target, &manifest)?;
    let local = target_sysroot(&pack.lib, &manifest);
    let libs = libraries(local.as_deref().unwrap_or(rust), &pack.target)?;
    let dest = out.join(&pack.target);
    // A single-target installation can share its root with the driver,
    // manual, user examples and toolchain. Only copy pack inputs.
    let install = || -> io::Result<()> {
        fs::create_dir(&dest)?;
        #[cfg(rv_scanner)]
        copy_tree(&pack.lib, &dest, true)?;
        #[cfg(not(rv_scanner))]
        for entry in fs::read_dir(&pack.lib)? {
            let file = entry?;
            let name = file.file_name();
            let s = name.to_string_lossy();
            let selected = matches!(s.as_ref(), "VERSION" | "stdlib-deps" | "packages" | "runtime")
                || (s.starts_with("librustv_") && (s.ends_with(".rlib") || s.ends_with(".rmeta")));
            if selected {
                copy(&file.path(), &dest.join(name))?;
            }
        }
        copy(
            &libs,
            &dest
                .join("target-std/lib/rustlib")
                .join(&pack.target)
                .join("lib"),
        )?;
        #[cfg(rv_scanner)]
        let metadata = crate::scanner::rv_sdk_export_manifest(manifest);
        #[cfg(not(rv_scanner))]
        let metadata = if local.is_some() {
            manifest
        } else {
            let mut output = String::new();
            for line in manifest.lines() {
                if line == "portable" {
                    output.push_str("target-std\n");
                }
                output.push_str(line);
                output.push('\n');
            }
            output
        };
        fs::write(dest.join("sdk.version"), metadata)
    };
    install().map_err(|e| format!("exporting {}: {e}", pack.target))?;
    Pack::open(dest, pack.target.clone())?;
    Ok(())
}

pub(super) fn export(kit: &Path, out: &Path, names: &[String]) -> Result<()> {
    let packs = installed_packs(kit, names)?;
    let output = std::path::absolute(out).map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .ok_or(USAGE)?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(kit.canonicalize().map_err(|e| e.to_string())?)
        || !matches!(output.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
    {
        return Err("choose a new export directory outside the SDK".into());
    }
    let stage = Work::new(&parent)?;
    let root = stage.0.join("packs");
    fs::create_dir(&root).map_err(|e| e.to_string())?;
    let rust = kit.join("toolchain/rust");
    for pack in &packs {
        copy_pack(pack, &rust, &root)?;
    }
    #[cfg(rv_scanner)]
    let files = crate::scanner::rv_sdk_export_notices().into_vec();
    #[cfg(not(rv_scanner))]
    let files = [
        "LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md",
        "LICENSE.color.txt", "LICENSE.math.txt", "LICENSE.syntax.txt",
        "LICENSE.unicode.txt", "LICENSE.roots.txt", "LICENSE.zones.txt", "runtime-notices", "licenses",
    ];
    for name in files {
        let source = kit.join(&name);
        if source.try_exists().map_err(|e| e.to_string())? {
            copy(&source, &root.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    let notices = rust.join("share/doc/rust");
    copy(&notices, &root.join("rust-notices"))
        .map_err(|e| format!("{}: {e}", notices.display()))?;
    fs::rename(&root, &output).map_err(|e| format!("{}: {e}", output.display()))?;
    println!("{}", output.display());
    Ok(())
}
