//! Hydrate and update an LFS checkout using the Linux SDK's matched Git and Git LFS.
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

enum Transport {
    Http(Option<super::git::HttpsCredentials>),
    Ssh,
}

pub fn rv_checkout_step(
    sdk: PathBuf,
    checkout: PathBuf,
    phase: String,
    expected: String,
) -> TaskFuture<Result<String, String>> {
    step(sdk, checkout, phase, expected, Transport::Http(None))
}

pub fn rv_checkout_step_https(
    sdk: PathBuf,
    checkout: PathBuf,
    phase: String,
    expected: String,
    pair: super::git::HttpsCredentials,
) -> TaskFuture<Result<String, String>> {
    step(sdk, checkout, phase, expected, Transport::Http(Some(pair)))
}

pub fn rv_checkout_step_ssh(
    sdk: PathBuf,
    checkout: PathBuf,
    phase: String,
    expected: String,
) -> TaskFuture<Result<String, String>> {
    step(sdk, checkout, phase, expected, Transport::Ssh)
}

fn step(
    sdk: PathBuf,
    checkout: PathBuf,
    phase: String,
    expected: String,
    transport: Transport,
) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        if !matches!(phase.as_str(), "check" | "fetch" | "pull") && !phase.starts_with("behind ") {
            return Err("unknown Git LFS checkout step".into());
        }
        run(&sdk, &checkout, &phase, &expected, &transport)
    }))
}

pub fn rv_sync(
    sdk: PathBuf,
    checkout: PathBuf,
    cloned: bool,
    public_origin: String,
) -> TaskFuture<Result<String, String>> {
    sync(sdk, checkout, cloned, public_origin, Transport::Http(None))
}

pub fn rv_sync_https(
    sdk: PathBuf,
    checkout: PathBuf,
    cloned: bool,
    expected: String,
    pair: super::git::HttpsCredentials,
) -> TaskFuture<Result<String, String>> {
    sync(sdk, checkout, cloned, expected, Transport::Http(Some(pair)))
}

// Preserve the combined API for existing SDK clients.
fn sync(
    sdk: PathBuf,
    checkout: PathBuf,
    cloned: bool,
    expected: String,
    transport: Transport,
) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let checkout_step = |phase: &str| run(&sdk, &checkout, phase, &expected, &transport);
        let mut status = checkout_step(if cloned { "check" } else { "fetch" })?;
        if status.starts_with("behind ") {
            status = checkout_step(&status)?;
        }
        if cloned && status == "ready" {
            status = "cloned".into();
        }
        if matches!(status.as_str(), "cloned" | "pulled" | "up_to_date") {
            if checkout_step("pull")? == "origin_mismatch" {
                return Ok("origin_mismatch".into());
            }
        }
        Ok(status
            .split_once(' ')
            .map_or(status.as_str(), |(kind, _)| kind)
            .into())
    }))
}

pub(super) fn engine_sandbox(root: &Path) -> Command {
    let libs = root.join("usr/lib/x86_64-linux-gnu");
    let mut cmd = Command::new(libs.join("ld-linux-x86-64.so.2"));
    cmd.env_clear()
        .arg("--library-path")
        .arg(&libs)
        .arg(root.join("usr/bin/bwrap"))
        .args([
            "--unshare-all",
            "--share-net",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--ro-bind",
        ])
        .arg(root)
        .arg("/")
        .args([
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--setenv",
            "HOME",
            "/tmp",
            "--setenv",
            "PATH",
            "/usr/bin:/bin",
            "--setenv",
            "LANG",
            "C",
        ]);
    for path in ["/etc/resolv.conf", "/etc/hosts"] {
        if Path::new(path).is_file() {
            cmd.args(["--ro-bind", path, path]);
        }
    }
    cmd
}

#[cfg(unix)]
struct SshBridge {
    server: std::process::Child,
    directory: tempfile::TempDir,
}

#[cfg(unix)]
impl Drop for SshBridge {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

#[cfg(unix)]
fn ssh_bridge(root: &Path, expected: &str) -> Result<SshBridge, String> {
    use std::os::{
        fd::OwnedFd,
        unix::{
            fs::{FileTypeExt, PermissionsExt},
            net::UnixListener,
        },
    };
    if !root.join("usr/bin/ssh").is_file() {
        return Err("installed SDK does not include OpenSSH".into());
    }
    let known = std::env::var_os("RUSTV_SSH_KNOWN_HOSTS").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".ssh/known_hosts")))
        .ok_or("SSH requires a known_hosts file")?
        .canonicalize()
        .map_err(|e| format!("unable to open SSH known_hosts: {e}"))?;
    if !known.is_file() {
        return Err("expected a regular SSH known_hosts file".into());
    }

    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    let helper = directory.path().join("ssh");
    std::fs::write(&helper, include_str!("lfs_ssh.py")).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o555))
        .map_err(|e| e.to_string())?;
    let listener =
        UnixListener::bind(directory.path().join("transport")).map_err(|e| e.to_string())?;
    let mut server = engine_sandbox(root);
    // The SDK's /etc/passwd has an entry for UID 0 in this private user
    // namespace. This still maps to the invoking user's UID on the host.
    server
        .args(["--uid", "0", "--gid", "0", "--ro-bind"])
        .arg(known)
        .arg("/tmp/known_hosts")
        .arg("--ro-bind")
        .arg(&helper)
        .arg("/tmp/ssh-helper");
    if let Some(identity) = super::git::selected_ssh_identity()? {
        server.arg("--ro-bind").arg(identity).args(["/tmp/identity","--setenv","RUSTV_LFS_IDENTITY","/tmp/identity"]);
    } else if let Some(path) = std::env::var_os("SSH_AUTH_SOCK") {
        let socket =
            std::fs::canonicalize(path).map_err(|e| format!("invalid SSH agent socket: {e}"))?;
        if !socket
            .metadata()
            .map_err(|e| e.to_string())?
            .file_type()
            .is_socket()
        {
            return Err("expected an SSH agent socket".into());
        }
        server.arg("--ro-bind").arg(socket).args([
            "/tmp/agent",
            "--setenv",
            "SSH_AUTH_SOCK",
            "/tmp/agent",
        ]);
    }
    let server = server
        .args([
            "--",
            "/usr/bin/python3",
            "-I",
            "/tmp/ssh-helper",
            "--rustv-serve",
            expected,
        ])
        .stdin(Stdio::from(OwnedFd::from(listener)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(SshBridge { server, directory })
}

fn run(
    sdk: &Path,
    checkout: &Path,
    phase: &str,
    expected: &str,
    transport: &Transport,
) -> Result<String, String> {
    let checkout = checkout.canonicalize().map_err(|e| e.to_string())?;
    if !std::fs::symlink_metadata(checkout.join(".git"))
        .map_err(|e| e.to_string())?
        .is_dir()
    {
        return Err("LFS requires a checkout with its own Git directory".into());
    }
    let root = sdk
        .join("engines")
        .canonicalize()
        .map_err(|e| format!("LFS requires the full Linux SDK: {e}"))?;
    if !root.join("usr/bin/git-lfs").is_file() {
        return Err("installed SDK does not include git-lfs".into());
    }
    let mut cmd = engine_sandbox(&root);
    cmd.args(["--dir", "/work", "--bind"])
        .arg(&checkout)
        .arg("/work")
        .args([
            "--chdir",
            "/work",
            "--setenv",
            "GIT_TERMINAL_PROMPT",
            "0",
            "--setenv",
            "GIT_LFS_SKIP_SMUDGE",
            "1",
            "--setenv",
            "GIT_CONFIG_NOSYSTEM",
            "1",
        ]);
    let mut settings = vec![
        ("filter.lfs.clean", "git-lfs clean -- %f"),
        ("filter.lfs.smudge", "git-lfs smudge -- %f"),
        ("filter.lfs.process", "git-lfs filter-process"),
        ("filter.lfs.required", "true"),
        ("credential.helper", ""),
        ("core.hooksPath", "/dev/null"),
        ("safe.directory", "/work"),
        ("http.followRedirects", "false"),
        ("core.fsmonitor", "false"),
    ];
    #[cfg(unix)]
    let _bridge;
    let mut input = Stdio::null();
    let kind = match transport {
        Transport::Ssh => {
            if expected.is_empty()
                || expected.starts_with('-')
                || expected.chars().any(|c| c.is_control())
                || !(expected.starts_with("ssh://")
                    || (!expected.contains("://")
                        && expected.contains('@')
                        && expected.contains(':')))
            {
                return Err("expected an SSH clone URL".into());
            }
            // A branch mismatch must be observable even without an agent or trusted key installed.
            // check and merge perform local operations; Git cannot start an SSH process there.
            cmd.args([
                "--setenv",
                "GIT_ALLOW_PROTOCOL",
                "ssh",
                "--setenv",
                "GIT_SSH_COMMAND",
                "/bin/false",
            ]);
            if matches!(phase, "fetch" | "pull") {
                #[cfg(unix)]
                {
                    _bridge = ssh_bridge(&root, expected)?;
                    cmd.arg("--ro-bind").arg(_bridge.directory.path()).args([
                        "/tmp/rustv-ssh",
                        "--setenv",
                        "GIT_SSH_COMMAND",
                        "/tmp/rustv-ssh/ssh",
                        "--setenv",
                        "GIT_SSH_VARIANT",
                        "ssh",
                        "--setenv",
                        "RUSTV_LFS_REMOTE",
                        expected,
                    ]);
                }
                #[cfg(not(unix))]
                return Err("SSH Git LFS requires the Linux SDK".into());
            }
            settings.extend([
                ("lfs.url", expected),
                ("remote.origin.lfsurl", expected),
                ("lfs.ssh.automultiplex", "false"),
                ("lfs.remote.autodetect", "false"),
                ("lfs.remote.searchall", "false"),
            ]);
            "ssh"
        }
        Transport::Http(pair) => {
            cmd.args(["--setenv", "GIT_ALLOW_PROTOCOL", "http:https"]);
            if let Some(pair) = pair {
                if !pair.permits(expected) {
                    return Err("remote differs from the authorized LFS credential origin".into());
                }
                use std::io::{Seek, Write};
                let mut file = tempfile::tempfile().map_err(|e| e.to_string())?;
                file.write_all(pair.store_record()?.as_bytes())
                    .and_then(|()| file.rewind())
                    .map_err(|e| e.to_string())?;
                input = Stdio::from(file);
                cmd.args(["--ro-bind-data", "0", "/tmp/credentials"]);
                settings.push(("credential.useHttpPath", "false"));
                settings.push(("credential.helper", "store --file=/tmp/credentials"));
            }
            "http"
        }
    };
    {
        if let Some(ca) = std::env::var_os("SSL_CERT_FILE") {
            let ca = std::fs::canonicalize(ca).map_err(|e| e.to_string())?;
            cmd.arg("--ro-bind").arg(ca).args([
                "/tmp/roots.pem",
                "--setenv",
                "GIT_SSL_CAINFO",
                "/tmp/roots.pem",
                "--setenv",
                "SSL_CERT_FILE",
                "/tmp/roots.pem",
            ]);
        }
    }
    cmd.args(["--setenv", "GIT_CONFIG_COUNT", &settings.len().to_string()]);
    for (i, (key, value)) in settings.iter().enumerate() {
        cmd.args([
            "--setenv",
            &format!("GIT_CONFIG_KEY_{i}"),
            key,
            "--setenv",
            &format!("GIT_CONFIG_VALUE_{i}"),
            value,
        ]);
    }
    let output = cmd
        .args([
            "--",
            "/usr/bin/timeout",
            "--kill-after=5",
            "900",
            "/bin/sh",
            "-ec",
            include_str!("lfs_sync.sh"),
            "rustv-lfs",
            phase,
            expected,
            kind,
        ])
        .stdin(input)
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!("SDK Git LFS {phase} failed ({})", output.status));
    }
    let status = std::str::from_utf8(&output.stdout)
        .map_err(|e| e.to_string())?
        .trim();
    match status {
        "ready" | "dirty" | "detached" | "origin_mismatch" | "behind" | "pulled" | "up_to_date"
        | "lfs_pulled" => Ok(status.into()),
        s if ["ahead ", "diverged ", "no_upstream ", "behind "]
            .iter()
            .any(|tag| s.starts_with(tag)) =>
        {
            Ok(status.into())
        }
        _ => Err("unexpected Git LFS status".into()),
    }
}
