// SPDX-License-Identifier: GPL-3.0-only
//! Select a published RustV release. Only the local, embedded installer runs.
//! The installer verifies the selected archive and preserves other versions.
use super::{driver_path, launch::Work, Result};
#[cfg(not(rv_scanner))]
use super::launch::option;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const REPO: &str = "https://github.com/ktheindifferent/RustV/releases";
const USAGE: &str = "usage: rustv update [--check] [--version X.Y.Z] [--from DIRECTORY] [--prefix DIRECTORY] [--no-path] [--lantern]";

fn query(curl: &str, args: &[impl AsRef<std::ffi::OsStr>]) -> Result<String> {
    let result = Command::new(curl)
        .args(args)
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
    String::from_utf8(result.stdout).map_err(|_| "invalid release response".into())
}

#[cfg(not(rv_scanner))]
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

#[cfg(not(rv_scanner))]
fn latest() -> Result<String> {
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let response = query(curl, &[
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
        &format!("{REPO}/latest"),
    ])?;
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

fn report(message: &str) -> Result<()> {
    use std::io::Write;
    writeln!(std::io::stdout().lock(), "{message}").map_err(|e| e.to_string())
}

fn add_lantern() -> Result<()> {
    #[cfg(portable_sdk)]
    return super::components::run(&["add".into(), "lantern".into()]);
    #[cfg(not(portable_sdk))]
    return Err("use a portable release kit to add the Lantern component".into());
}

fn installer(scratch: &Work) -> Result<PathBuf> {
    #[cfg(windows)]
    let (name, bytes) = ("install.ps1", include_bytes!("../install.ps1"));
    #[cfg(not(windows))]
    let (name, bytes) = ("install.sh", include_bytes!("../install.sh"));
    let script = scratch.0.join(name);
    fs::write(&script, bytes).map_err(|e| e.to_string())?;
    Ok(script)
}

fn install(mut cmd: Command) -> Result<()> {
    let status = cmd
        .status()
        .map_err(|e| format!("cannot start the RustV installer: {e}"))?;
    if !status.success() {
        return Err(format!("SDK installation failed ({status})"));
    }
    Ok(())
}

#[cfg(rv_scanner)]
pub(super) fn run(args: &[OsString]) -> Result<()> {
    use super::scanner::{self, rv_UpdateAction as Action, rv_UpdateArg as Arg, RvList};
    use std::path::Path;
    let path = |i: u64| Path::new(&args[i as usize]);
    let words = args.iter().map(|s| s.to_str().unwrap_or("").to_owned()).collect();
    let (notice, action) = scanner::rv_update_plan(
        RvList::new(words), USAGE.into(), include_str!("../VERSION").trim().into(),
        |i| args[i as usize].to_str().is_some(),
        |i| path(i).join("SHA256SUMS").is_file(),
        |i| path(i).display().to_string(),
        || scanner::rv_update_latest(REPO.into(), cfg!(windows), |request| {
            let words = request.into_vec();
            query(&words[0], &words[1..])
        }),
    )?;
    report(&notice)?;
    let plan = match action {
        Action::v_Done => return Ok(()),
        Action::v_Lantern => return add_lantern(),
        Action::v_Install(plan) => plan,
    };
    let default = plan.p_prefix.is_none().then(current_prefix).flatten();
    let invocation = scanner::rv_update_command(plan, cfg!(windows), default.is_some());
    let scratch = Work::new(&env::temp_dir())?;
    let script = installer(&scratch)?;
    let mut cmd = Command::new(invocation.p_shell);
    // A PowerShell 7 parent may have incompatible modules.
    #[cfg(windows)]
    cmd.env_remove("PSModulePath");
    cmd.args(invocation.p_options.into_vec()).arg(script);
    for arg in invocation.p_arguments.into_vec() {
        match arg {
            Arg::v_Value(s) => cmd.arg(s),
            Arg::v_Directory(i) => cmd.arg(std::path::absolute(path(i)).map_err(|e| e.to_string())?),
            Arg::v_DefaultPrefix => {
                let prefix = default.as_ref().ok_or("missing installation prefix")?;
                cmd.arg(std::path::absolute(prefix).map_err(|e| e.to_string())?)
            }
        };
    }
    install(cmd)
}

#[cfg(not(rv_scanner))]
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
                return report(USAGE);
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
    report(&format!("Installed RustV {current}\nSelected RustV {selected}"))?;
    if newer {
        report("A newer SDK is available.")?;
    } else if specified.is_none() && source.is_none() {
        report("Already up to date.")?;
    }
    if !check && lantern && !newer && source.is_none() && specified.is_none() && prefix.is_none() {
        return add_lantern();
    }
    if check || !newer && source.is_none() && specified.is_none() && prefix.is_none() {
        return Ok(());
    }
    let scratch = Work::new(&env::temp_dir())?;
    #[cfg(windows)]
    let mut cmd = {
        let script = installer(&scratch)?;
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
        let script = installer(&scratch)?;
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
    install(cmd)
}
