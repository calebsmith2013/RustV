// SPDX-License-Identifier: GPL-3.0-only
//! Parse application manifests with the lockfile's existing TOML parser.
//! The seed compiler needs only rustc. Pass validated string pairs to it
//! without evaluating a shell, build script or Cargo project.
use std::io::{self, Write};
use std::path::{Component, Path};
use toml::{Table, Value};

const LIMIT: u64 = 64 * 1024;

fn fields(table: &Table, allowed: &[&str], section: &str) -> Result<(), String> {
    if let Some(key) = table.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(format!(
            "unknown {section} key {key:?}. Expected {}",
            allowed.join(", ")
        ));
    }
    Ok(())
}

fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or_else(|| format!("{key} must be a nonempty string without control characters"))
}

fn source<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    source_path(value, key, ".rv")
}

fn source_path<'a>(value: &'a Value, key: &str, suffix: &str) -> Result<&'a str, String> {
    let name = string(value, key)?;
    if name.contains(['\\', ':'])
        || !name.ends_with(suffix)
        || !Path::new(name)
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
    {
        return Err(format!(
            "{key} needs a relative {suffix} file inside this project"
        ));
    }
    Ok(name)
}

fn package_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    matches!(
        bytes.next(),
        Some(b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_')
    ) && name.len() <= 96
        && bytes.all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

fn parse(raw: &str) -> Result<Vec<u8>, String> {
    let root = raw.parse::<Table>().map_err(|e| e.to_string())?;
    let mut output = vec![];
    let mut pair = |key: &str, value: &str| {
        output.extend_from_slice(key.as_bytes());
        output.push(0);
        output.extend_from_slice(value.as_bytes());
        output.push(0);
    };
    if let Some(workspace) = root.get("workspace") {
        let table = workspace.as_table().ok_or("expected a [workspace] table")?;
        if !table.contains_key("members")
            && table
                .keys()
                .all(|key| matches!(key.as_str(), "siblings" | "mounts"))
        {
            return Err("this is a Cargo migration workspace. Use rustv project check".into());
        }
        fields(&root, &["workspace"], "workspace manifest")?;
        fields(table, &["members"], "workspace")?;
        let members = table
            .get("members")
            .and_then(Value::as_array)
            .filter(|items| (1..=256).contains(&items.len()))
            .ok_or("workspace.members must list between 1 and 256 directories")?;
        for item in members {
            let name = string(item, "workspace.members")?;
            if name.contains(['\\', ':'])
                || name.split('/').any(|s| matches!(s, "" | "." | ".."))
                || Path::new(name).is_absolute()
            {
                return Err(
                    "workspace.members needs relative directories inside the workspace".into(),
                );
            }
            pair("member", name);
        }
        return Ok(output);
    }
    fields(&root, &["package", "dependencies"], "manifest")?;
    if let Some(package) = root.get("package") {
        let package = package.as_table().ok_or("expected a [package] table")?;
        fields(package, &["name", "version", "entry", "sources"], "package")?;
        if let Some(name) = package.get("name") {
            let name = string(name, "package.name")?;
            if !package_name(name) {
                return Err("package.name needs a short name using letters, digits, _ or -".into());
            }
            pair("name", name);
        }
        if let Some(version) = package.get("version") {
            pair("version", string(version, "package.version")?);
        }
        if let Some(entry) = package.get("entry") {
            pair("entry", source(entry, "package.entry")?);
        }
        if let Some(list) = package.get("sources") {
            pair("explicit", "yes");
            for file in list
                .as_array()
                .ok_or("package.sources must be an array of .rv paths")?
            {
                pair("source", source(file, "package.sources")?);
            }
        }
    }
    if let Some(deps) = root.get("dependencies") {
        for (name, value) in deps.as_table().ok_or("expected a [dependencies] table")? {
            if !package_name(name) {
                return Err(format!("invalid dependency name {name:?}"));
            }
            let path = if let Some(spec) = value.as_table() {
                fields(spec, &["path"], "dependency")?;
                spec.get("path").ok_or("local dependencies need a path")?
            } else {
                value
            };
            let path = string(path, name)?;
            if path.contains(['\\', ':']) || Path::new(path).is_absolute() {
                return Err(format!("use a relative path for local dependency {name}"));
            }
            pair("dependency", name);
            pair("path", path);
        }
    }
    Ok(output)
}

// Keep the TOML dependency in the existing native helper. Only validated
// data crosses the boundary, never compiler flags or command strings.
fn programs(raw: &str) -> Result<Vec<u8>, String> {
    let root = raw.parse::<Table>().map_err(|e| e.to_string())?;
    fields(&root, &["program"], "program manifest")?;
    let rows = root
        .get("program")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty())
        .ok_or("expected at least one [[program]]")?;
    let mut names = std::collections::BTreeSet::new();
    let mut output = Vec::new();
    let mut pair = |key: &str, value: &str| {
        output.extend_from_slice(key.as_bytes());
        output.push(0);
        output.extend_from_slice(value.as_bytes());
        output.push(0);
    };
    for row in rows {
        let row = row.as_table().ok_or("expected [[program]] tables")?;
        fields(
            row,
            &[
                "name",
                "sources",
                "rust-host",
                "sdk-crates",
                "deny-warnings",
            ],
            "program",
        )?;
        let name = string(row.get("name").ok_or("missing program name")?, "name")?;
        let folded = name.to_ascii_uppercase();
        let reserved = matches!(folded.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || matches!(
                folded.as_bytes(),
                [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
            );
        if !package_name(name) || reserved || !names.insert(folded) {
            return Err(format!("invalid or duplicate program name {name:?}"));
        }
        pair("program", name);
        if let Some(host) = row.get("rust-host") {
            pair("host", source_path(host, "rust-host", ".rs")?);
            if let Some(crates) = row.get("sdk-crates") {
                for dep in crates
                    .as_array()
                    .ok_or("sdk-crates needs an array of names")?
                {
                    pair("crate", string(dep, "sdk-crates")?);
                }
            }
            if let Some(strict) = row.get("deny-warnings") {
                if strict.as_bool().ok_or("deny-warnings needs a boolean")? {
                    pair("strict", "true");
                }
            }
        } else if row.contains_key("sdk-crates") || row.contains_key("deny-warnings") {
            return Err("sdk-crates and deny-warnings require rust-host".into());
        }
        let mut sources = std::collections::BTreeSet::new();
        if let Some(files) = row.get("sources") {
            for file in files
                .as_array()
                .ok_or("sources needs an array of .rv files")?
            {
                let path = source(file, "sources")?;
                if !sources.insert(Path::new(path)) {
                    return Err(format!("duplicate source {path:?} in {name}"));
                }
                pair("source", path);
            }
        }
        if !row.contains_key("rust-host") && sources.is_empty() {
            return Err(format!("program {name} needs sources or a rust-host"));
        }
    }
    Ok(output)
}

pub(super) fn read(path: &Path, group: bool) -> Result<(), String> {
    use std::io::Read;
    let mut raw = String::new();
    let error = |e: io::Error| format!("{}: {e}", path.display());
    std::fs::File::open(path)
        .map_err(error)?
        .take(LIMIT + 1)
        .read_to_string(&mut raw)
        .map_err(error)?;
    if raw.len() as u64 > LIMIT {
        return Err(format!("{} exceeds 64 KiB", path.display()));
    }
    let result = (if group { programs(&raw) } else { parse(&raw) })
        .map_err(|msg| format!("{}: {msg}", path.display()))?;
    io::stdout().write_all(&result).map_err(|e| e.to_string())
}

// The same locked SHA-256 implementation serves every compiler stage. Read
// the entire NUL-delimited request before answering so large projects cannot
// deadlock on a full stdout pipe, including on Windows.
pub fn hash_files() -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::io::{self, Read};
    let mut request = String::new();
    io::stdin()
        .read_to_string(&mut request)
        .map_err(|e| e.to_string())?;
    let mut lines = String::new();
    for name in request.split_terminator('\0') {
        let mut file = std::fs::File::open(name).map_err(|e| format!("{name}: {e}"))?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err(format!("expected a regular dependency file: {name}"));
        }
        let mut digest = Sha256::new();
        io::copy(&mut file, &mut digest).map_err(|e| format!("{name}: {e}"))?;
        lines.push_str(&format!("{:x}\n", digest.finalize()));
    }
    print!("{lines}");
    Ok(())
}
