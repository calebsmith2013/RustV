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
    let name = string(value, key)?;
    if name.contains(['\\', ':'])
        || !name.ends_with(".rv")
        || !Path::new(name)
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
    {
        return Err(format!(
            "{key} needs a relative .rv file inside this project"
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
    if root.contains_key("workspace") {
        return Err("this is a Cargo migration workspace. Use rustv project check".into());
    }
    fields(&root, &["package", "dependencies"], "manifest")?;
    let mut output = vec![];
    let mut pair = |key: &str, value: &str| {
        output.extend_from_slice(key.as_bytes());
        output.push(0);
        output.extend_from_slice(value.as_bytes());
        output.push(0);
    };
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

pub(super) fn read(path: &Path) -> Result<(), String> {
    use std::io::Read;
    let mut raw = String::new();
    let error = |e: io::Error| format!("{}: {e}", path.display());
    std::fs::File::open(path)
        .map_err(error)?
        .take(LIMIT + 1)
        .read_to_string(&mut raw)
        .map_err(error)?;
    if raw.len() as u64 > LIMIT {
        return Err("RustV.toml exceeds 64 KiB".into());
    }
    let result = parse(&raw).map_err(|msg| format!("{}: {msg}", path.display()))?;
    io::stdout().write_all(&result).map_err(|e| e.to_string())
}
