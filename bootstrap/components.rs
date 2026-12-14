// SPDX-License-Identifier: GPL-3.0-only
//! Optional native-host libraries. The installed SDK pins both the archive
//! and its inventory. Neither the download nor the offline folder supplies
//! the expected digest. Publish the two targets together by directory rename.
use super::{driver_path, launch::Work, Result};
use sha2::{Digest, Sha256};
use std::{ffi::OsString, fs, io, path::Path, process::Command};

const USAGE: &str =
    "usage: rustv sdk list | rustv sdk add lantern [--from DIRECTORY] | rustv sdk verify lantern";
const RELEASES: &str = "https://github.com/ktheindifferent/RustV/releases/download";

fn digest(path: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    let mut input = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    io::copy(&mut input, &mut hasher).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn verify(folder: &Path, inventory: &str) -> Result<()> {
    let mut expected = std::collections::BTreeMap::new();
    for line in inventory.lines() {
        let (hash, name) = line.split_once("  ").ok_or("invalid Lantern inventory")?;
        if hash.len() != 64 || expected.insert(name, hash).is_some() {
            return Err("invalid Lantern inventory".into());
        }
    }
    for file in [
        "lantern-engine/librustv_visual.rlib",
        "lantern-web/lib/librustv_web.rlib",
        "lantern-web/player.html",
    ] {
        if !expected.contains_key(file) {
            return Err(format!("missing {file} from Lantern inventory"));
        }
    }
    let mut dirs = vec![folder.to_owned()];
    while let Some(dir) = dirs.pop() {
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(format!("missing Lantern directory {}", dir.display()));
        }
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            let kind = path.symlink_metadata().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = path
                .strip_prefix(folder)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if !kind.is_file() || expected.remove(name.as_str()) != Some(digest(&path)?.as_str()) {
                return Err(format!("unexpected or damaged Lantern file {name}"));
            }
        }
    }
    if let Some(name) = expected.keys().next() {
        return Err(format!("missing Lantern file {name}"));
    }
    Ok(())
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let components = driver_path()?.with_file_name("components");
    let manifest = components.join("lantern.sha256");
    let installed = components.join("lantern");
    let from = match args {
        [verb] if verb == "list" => {
            let state = if installed.is_dir() {
                "installed"
            } else if manifest.is_file() {
                "available"
            } else {
                "unavailable in this kit"
            };
            println!("lantern  {state}  Native windows, audio, previews and compiled WebAssembly");
            return Ok(());
        }
        [verb, name] if (verb == "add" || verb == "verify") && name == "lantern" => None,
        [verb, name, flag, source]
            if verb == "add" && name == "lantern" && flag == "--from" && !source.is_empty() =>
        {
            Some(Path::new(source))
        }
        _ => return Err(USAGE.into()),
    };
    if !manifest.is_file() {
        return Err(
            "this SDK has no matching Lantern component. Use a native-host RustV release kit"
                .into(),
        );
    }
    let info = read(&manifest)?;
    let (pin, inventory) = info
        .split_once('\n')
        .ok_or("incomplete Lantern component manifest")?;
    let (expected, name) = pin.split_once("  ").ok_or("missing Lantern archive name")?;
    if !name.starts_with("rustv-")
        || !name.ends_with("-lantern.tar.gz")
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_'))
    {
        return Err("invalid Lantern archive name".into());
    }
    if installed.symlink_metadata().is_ok() || args[0] == "verify" {
        verify(&installed, inventory)?;
        println!(
            "Verified installed Lantern libraries for {}",
            env!("RUSTV_PORTABLE_HOST")
        );
        return Ok(());
    }
    let work = Work::new(&components)?;
    let archive = work.0.join("package.tar.gz");
    if let Some(folder) = from {
        fs::copy(folder.join(name), &archive).map_err(|e| format!("cannot copy {name}: {e}"))?;
    } else {
        let version = include_str!("../VERSION").trim();
        if version.ends_with("-dev") {
            return Err("development SDKs need rustv sdk add lantern --from DIRECTORY".into());
        }
        let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
        let status = Command::new(curl)
            .args([
                "-q",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--tlsv1.2",
                "--fail",
                "--location",
                "--show-error",
                "--retry",
                "2",
                "--connect-timeout",
                "30",
                "--max-time",
                "1200",
                "--output",
            ])
            .arg(&archive)
            .arg(format!("{RELEASES}/v{version}/{name}"))
            .status()
            .map_err(|e| format!("cannot download with {curl}: {e}. Try --from DIRECTORY"))?;
        if !status.success() {
            return Err(format!("could not download {name} for RustV {version}"));
        }
    }
    if digest(&archive)? != expected {
        return Err(format!(
            "SHA-256 mismatch for {name}. This SDK requires its exact matching component"
        ));
    }
    // Only the authenticated, release-built archive reaches the extractor.
    let extract = work.0.join("staged");
    fs::create_dir(&extract).map_err(|e| e.to_string())?;
    let tar = if cfg!(windows) { "tar.exe" } else { "tar" };
    let status = Command::new(tar)
        .env_remove("TAR_OPTIONS")
        .args(["-xzf"])
        .arg(&archive)
        .arg("-C")
        .arg(&extract)
        .status()
        .map_err(|e| format!("cannot unpack with {tar}: {e}"))?;
    if !status.success() {
        return Err("could not extract Lantern component".into());
    }
    verify(&extract, inventory)?;
    fs::rename(&extract, &installed).map_err(|e| format!("cannot install Lantern: {e}"))?;
    println!("Installed Lantern. Try rustv play --native or rustv package --compiled");
    Ok(())
}
