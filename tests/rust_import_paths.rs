// SPDX-License-Identifier: GPL-3.0-only

// Gitbox ac2fcf9. Path, profile and shard-name helpers from the pinned source.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

const PART_PREFIX: &str = "part-";
const PART_SUFFIX: &str = ".parquet";

fn usable_parent(output_path: &Path) -> Result<PathBuf, String> {
    output_path
        .file_name()
        .ok_or_else(|| format!("Parquet output must name a file: {}", output_path.display()))?;
    match output_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => Ok(parent.to_path_buf()),
        _ => Ok(PathBuf::from(".")),
    }
}

fn research_base_profile(profile: &str) -> Option<&str> {
    let (base, digest) = profile.rsplit_once("-research-v1-")?;
    (digest.len() == 12 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(base)
}

fn generated_filename(path: &str) -> bool {
    let filename = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    filename.ends_with(".map")
        || filename
            .rsplit_once('.')
            .is_some_and(|(stem, _)| stem.ends_with(".min"))
}

fn safe_path_component(component: &str) -> bool {
    !component.is_empty()
        && component != "."
        && component != ".."
        && !component.contains(['/', '\\', '\0'])
}

fn valid_snapshot_commit_id(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse_part_index(name: &OsStr) -> Option<u64> {
    let name = name.to_str()?;
    let digits = name.strip_prefix(PART_PREFIX)?.strip_suffix(PART_SUFFIX)?;
    (digits.len() >= 5 && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

fn partial_path_for(output_path: &Path) -> Result<PathBuf, String> {
    let file_name = output_path
        .file_name()
        .ok_or_else(|| format!("Parquet output must name a file: {}", output_path.display()))?;
    let mut partial_name = OsString::from(file_name);
    partial_name.push(format!(".{}.partial", std::process::id()));
    Ok(output_path.with_file_name(partial_name))
}

fn export_manifest_path(output_path: &Path) -> PathBuf {
    // Hidden sidecars are ignored by directory-oriented Parquet readers and by
    // common Hadoop-style dataset discovery.  Keeping a visible JSON file next
    // to each .parquet file makes those readers try to parse JSON as Parquet.
    let mut file_name = OsStr::new(".").to_os_string();
    file_name.push(output_path.file_name().unwrap_or_default());
    file_name.push(".manifest.json");
    output_path.with_file_name(file_name)
}
