// SPDX-License-Identifier: GPL-3.0-only
//! Read and stage files, validate manifests and edit TOML. The shared
//! RustV library codec owns archive layout, path rules and checksums.
use super::manifest;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

#[path = "../../../bootstrap/values/zip_members.rs"]
mod host;
include!(concat!(env!("RUSTV_CORE_DIR"), "/library_archive.rs"));

use self::rustv as hashes;
#[path = "../../../bootstrap/values/host_sha256_stream.rs"]
mod stream;
pub(crate) use stream::Sha256;

type Result<T> = std::result::Result<T, String>;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn contents(
    root: &Path,
    folder: &Path,
    files: &mut BTreeMap<String, std::path::PathBuf>,
    limit: usize,
) -> Result<()> {
    for entry in fs::read_dir(folder).map_err(error)? {
        let entry = entry.map_err(error)?;
        let path = entry.path();
        let name = path
            .strip_prefix(root)
            .map_err(error)?
            .to_str()
            .ok_or("archive paths must be UTF-8")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        if !rustv::rv_library_name(name.clone()) {
            return Err(format!("invalid archive path {name:?}"));
        }
        let kind = entry.file_type().map_err(error)?;
        if kind.is_dir() {
            contents(root, &path, files, limit)?;
        } else if kind.is_file() {
            if files.len() >= limit {
                return Err("library exceeds 4096 files".into());
            }
            files.insert(name, path);
        } else {
            return Err(format!("expected a regular archive file {name}"));
        }
    }
    Ok(())
}

fn bounded(reader: impl Read, remaining: &mut u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    reader
        .take(*remaining + 1)
        .read_to_end(&mut data)
        .map_err(error)?;
    *remaining = remaining
        .checked_sub(data.len() as u64)
        .ok_or("archive size limit exceeded")?;
    Ok(data)
}

fn pack(root: &Path, output: &Path) -> Result<String> {
    let mut files = BTreeMap::new();
    let (count, mut remaining, _) = rustv::rv_library_limits();
    contents(root, root, &mut files, count as usize - 1)?;
    let mut entries = Vec::with_capacity(files.len());
    for (name, path) in files {
        let data = bounded(File::open(path).map_err(error)?, &mut remaining)?;
        entries.push(rustv::rv_entry(name, data.into()));
    }
    let archive = rustv::rv_library_pack(rustv::RvList::new(entries))?;
    let mut file = File::create_new(output).map_err(error)?;
    file.write_all(&archive).map_err(error)?;
    Ok(rustv::rv_sha256(archive))
}

// Reject paths leaving the extracted project *before* the driver starts
// resolving manifests. Every edge names a sibling in this archive.
fn check_manifest(data: &[u8]) -> Result<()> {
    if data.len() > 65536 {
        return Err("library manifest exceeds 64 KiB".into());
    }
    let text = std::str::from_utf8(data).map_err(error)?;
    manifest::parse(text)?;
    let table = text.parse::<toml::Table>().map_err(error)?;
    let package = table
        .get("package")
        .and_then(toml::Value::as_table)
        .ok_or("missing package")?;
    if !["name", "entry", "sources"]
        .iter()
        .all(|key| package.contains_key(*key))
    {
        return Err("expected a complete library manifest".into());
    }
    if let Some(deps) = table.get("dependencies").and_then(toml::Value::as_table) {
        for path in deps.values() {
            let name = path
                .as_str()
                .and_then(|p| p.strip_prefix("../dep-"))
                .ok_or("dependency must stay inside the archive")?;
            if name.len() != 4 || !name.bytes().all(|c| c.is_ascii_digit()) {
                return Err("invalid archived dependency".into());
            }
        }
    }
    Ok(())
}

fn unpack(input: &Path, root: &Path, expected: Option<&str>) -> Result<String> {
    let (_, _, mut budget) = rustv::rv_library_limits();
    let file = File::open(input).map_err(error)?;
    if !file.metadata().map_err(error)?.is_file() {
        return Err("expected a library ZIP file".into());
    }
    let data = bounded(file, &mut budget)?;
    let (actual, entries) = rustv::rv_library_unpack(data.into(), expected.map(str::to_owned))?;
    let mut files = Vec::with_capacity(entries.len());
    for entry in entries.into_vec() {
        let name = std::str::from_utf8(&entry.p_name).map_err(error)?;
        if matches!(name.split_once('/'), Some((_, "RustV.toml"))) {
            check_manifest(&entry.p_data)?;
        }
        files.push((name.to_owned(), entry.p_data));
    }
    // Extract only regular files into a new directory under private staging.
    // Never invoke a system unzip command or restore ZIP metadata.
    fs::create_dir(root).map_err(error)?;
    for (name, bytes) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).map_err(error)?;
        File::create_new(path)
            .and_then(|mut f| f.write_all(&bytes))
            .map_err(error)?;
    }
    Ok(actual)
}

fn attach(path: &Path, key: &str, target: &str, replace: bool) -> Result<()> {
    use toml_edit::{value, DocumentMut, Item, Table};
    if !manifest::package_name(key) {
        return Err("invalid dependency key".into());
    }
    let raw = fs::read_to_string(path).map_err(error)?;
    let mut document = raw.parse::<DocumentMut>().map_err(error)?;
    let deps = document
        .entry("dependencies")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or("expected a dependencies table")?;
    if let Some(item) = deps.get_mut(key) {
        if !replace {
            return Err(format!(
                "dependency {key} already exists. Use --as NAME or --replace"
            ));
        }
        if let Some(table) = item.as_table_like_mut() {
            table.insert("path", value(target));
        } else {
            *item = value(target);
        }
    } else {
        deps.insert(key, value(target));
    }
    let text = document.to_string();
    manifest::parse(&text)?;
    print!("{text}");
    Ok(())
}

pub fn run(args: &[OsString]) -> Result<()> {
    let string = |i: usize| {
        args[i]
            .to_str()
            .ok_or_else(|| "expected UTF-8 archive option".to_owned())
    };
    let value = match args {
        [_, dir, out] if string(0)? == "pack" => pack(dir.as_ref(), out.as_ref())?,
        [_, file, dir, ..] if args.len() <= 4 && string(0)? == "unpack" => {
            let expected = if args.len() == 4 {
                Some(string(3)?)
            } else {
                None
            };
            unpack(file.as_ref(), dir.as_ref(), expected)?
        }
        [_, file, _, _, ..] if args.len() <= 5 && string(0)? == "attach" => {
            return attach(
                file.as_ref(),
                string(2)?,
                string(3)?,
                args.len() == 5 && string(4)? == "--replace",
            )
        }
        _ => return Err("expected archive pack, unpack or attach".into()),
    };
    println!("{value}");
    Ok(())
}
