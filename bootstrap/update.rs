// SPDX-License-Identifier: GPL-3.0-only
//! Select a published RustV release. Only the local, embedded installer runs.
//! The installer verifies the selected archive and preserves other versions.
use super::{
    driver_path,
    launch::{option, Work},
    Result,
};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const REPO: &str = "https://github.com/ktheindifferent/RustV/releases";
const USAGE: &str = "usage: rustv update [--check] [--version X.Y.Z] [--from DIRECTORY] [--prefix DIRECTORY] [--no-path] [--lantern]";

fn version(raw: &str) -> Result<([u32; 3], bool)> {
    let number = raw.strip_suffix("-dev").unwrap_or(raw);
    let bad = "expected a RustV version such as 0.0.8";
    let mut parts = number.split('.');
    let mut value = [0; 3];
    for n in &mut value {
        let part = parts.next().ok_or(bad)?;
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad.into());
        }
        *n = part.parse().map_err(|_| bad)?;
        if n.to_string() != part {
            return Err(bad.into());
        }
    }
    if parts.next().is_some() {
        return Err(bad.into());
    }
    Ok((value, number == raw))
}

fn latest() -> Result<String> {
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let result = Command::new(curl)
        .args([
            "-q",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--tlsv1.2",
            "--head",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "30",
            "--output",
            null,
            "--write-out",
            "%{url_effective}",
        ])
        .arg(format!("{REPO}/latest"))
        .output()
        .map_err(|e| {
            format!("cannot query releases using {curl}: {e}. Use --from for a local distribution.")
        })?;
    if !result.status.success() {
        return Err(format!(
            "release lookup failed: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    let response = String::from_utf8(result.stdout).map_err(|_| "invalid release response")?;
    let tag = response
        .strip_prefix(&format!("{REPO}/tag/v"))
        .ok_or("unexpected GitHub release redirect")?;
    if !version(tag)?.1 {
        return Err("expected a stable release".into());
    }
    Ok(tag.to_owned())
}

fn current_prefix() -> Option<PathBuf> {
    let driver = driver_path().ok()?;
    let kit = driver.parent()?;
    if !kit.join(".rustv-install").is_file() {
        return None;
    }
    #[cfg(windows)]
    {
        Some(kit.parent()?.to_path_buf())
    }
    #[cfg(not(windows))]
    {
        let share = kit.parent()?.parent()?;
        if !share.ends_with("share") || !kit.parent()?.ends_with("rustv") {
            return None;
        }
        let prefix = share.parent()?;
        if env::var_os("HOME")
            .map(|s| PathBuf::from(s).join(".local"))
            .as_deref()
            == Some(prefix)
        {
            return None;
        }
        Some(prefix.to_owned())
    }
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let mut args = args.to_vec();
    let specified = option(&mut args, "--version")?
        .map(OsString::into_string)
        .transpose()
        .map_err(|_| "expected a version")?;
    let source = option(&mut args, "--from")?.map(PathBuf::from);
    let prefix = option(&mut args, "--prefix")?.map(PathBuf::from);
    let (mut check, mut no_path, mut lantern) = (false, false, false);
    for arg in args {
        match arg.to_str() {
            Some("--lantern") if !lantern => lantern = true,
            Some("--check") if !check => check = true,
            Some("--no-path") if !no_path => no_path = true,
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        }
    }
    if let Some(path) = &source {
        if !path.join("SHA256SUMS").is_file() {
            return Err(format!("missing SHA256SUMS in {}", path.display()));
        }
    }
    let current = include_str!("../VERSION").trim();
    let selected = match &specified {
        Some(raw) => raw.clone(),
        None if source.is_some() => current.to_owned(),
        None => latest()?,
    };
    let next = version(&selected)?;
    if !next.1 && source.is_none() {
        return Err("a development SDK needs --from DIRECTORY".into());
    }
    let newer = next > version(current)?;
    println!("Installed RustV {current}\nSelected RustV {selected}");
    if newer {
        println!("A newer SDK is available.");
    } else if specified.is_none() && source.is_none() {
        println!("Already up to date.");
    }
    if !check && lantern && !newer && source.is_none() && specified.is_none() && prefix.is_none() {
        #[cfg(portable_sdk)]
        return super::components::run(&["add".into(), "lantern".into()]);
        #[cfg(not(portable_sdk))]
        return Err("use a portable release kit to add the Lantern component".into());
    }
    if check || !newer && source.is_none() && specified.is_none() && prefix.is_none() {
        return Ok(());
    }
    let scratch = Work::new(&env::temp_dir())?;
    #[cfg(windows)]
    let mut cmd = {
        let script = scratch.0.join("install.ps1");
        fs::write(&script, include_bytes!("../install.ps1")).map_err(|e| e.to_string())?;
        let mut shell = Command::new("powershell.exe");
        // A PowerShell 7 parent can pass modules that Windows PowerShell
        // cannot load. Let powershell.exe initialize its own search path.
        shell
            .env_remove("PSModulePath")
            .args(["-NoProfile", "-NonInteractive", "-File"])
            .arg(script)
            .arg("-Release");
        shell
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let script = scratch.0.join("install.sh");
        fs::write(&script, include_bytes!("../install.sh")).map_err(|e| e.to_string())?;
        let mut shell = Command::new("sh");
        shell.arg(script).arg("--release");
        shell
    };
    cmd.arg(selected);
    if let Some(path) = source {
        cmd.arg(if cfg!(windows) { "-From" } else { "--from" })
            .arg(std::path::absolute(path).map_err(|e| e.to_string())?);
    }
    if let Some(path) = prefix.or_else(current_prefix) {
        cmd.arg(if cfg!(windows) {
            "-InstallRoot"
        } else {
            "--prefix"
        })
        .arg(std::path::absolute(path).map_err(|e| e.to_string())?);
    }
    if lantern {
        cmd.arg(if cfg!(windows) { "-Lantern" } else { "--lantern" });
    }
    if no_path {
        cmd.arg(if cfg!(windows) {
            "-NoPath"
        } else {
            "--no-path"
        });
    }
    let status = cmd
        .status()
        .map_err(|e| format!("cannot start the RustV installer: {e}"))?;
    if !status.success() {
        return Err(format!("SDK installation failed ({status})"));
    }
    Ok(())
}
