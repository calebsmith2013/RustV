//! Anonymous HTTP(S) transport for public repositories. Application builds use
//! the SDK Git engine if libgit2 exhausts transient retries or encounters SHA-256.
use super::{public_http, worker, TaskFuture};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

pub(super) struct ExternalTransport {
    pub sdk: PathBuf,
    pub exporting: bool,
    pub quiet: bool,
}

fn retryable(error: &git2::Error) -> bool {
    use git2::{ErrorClass, ErrorCode};
    let message = error.message().to_ascii_lowercase();
    if error.code() == ErrorCode::Certificate
        || [
            "certificate",
            "hostname does not match",
            "peer verification failed",
            "self signed",
            "self-signed",
            "unable to get local issuer",
            "unknown ca",
        ]
        .iter()
        .any(|s| message.contains(s))
    {
        return false;
    }
    match error.class() {
        ErrorClass::Ssl | ErrorClass::Net => true,
        ErrorClass::Http | ErrorClass::Os => [
            "status code: 408",
            "status code: 429",
            "status code: 500",
            "status code: 502",
            "status code: 503",
            "status code: 504",
            "timed out",
            "timeout",
            "connection reset",
            "connection aborted",
            "unexpected eof",
            "early eof",
            "temporarily unavailable",
        ]
        .iter()
        .any(|s| message.contains(s)),
        _ => false,
    }
}

impl ExternalTransport {
    pub(super) fn transfer(
        &self,
        operation: &str,
        remote: &str,
        checkout: &Path,
        mut builtin: impl FnMut() -> Result<(), git2::Error>,
    ) -> Result<(), String> {
        for attempt in 1..=3 {
            let error = match builtin() {
                Ok(()) => return Ok(()),
                Err(error) => error,
            };
            let temporary = retryable(&error);
            let detail = error.message().to_ascii_lowercase();
            let object_format = detail.contains("unknown remote object format")
                || detail.contains("unsupported object format")
                || detail.contains("unsupported extension name extensions.objectformat");
            if temporary && attempt < 3 {
                if !self.quiet {
                    eprintln!("retry HTTPS {operation} with built-in transport ({}/3) after transient error: {error}", attempt + 1);
                }
                std::thread::sleep(Duration::from_millis(500 * attempt));
                continue;
            }
            if object_format && self.exporting {
                return Err(format!("HTTPS {operation} failed for {}: the remote uses Git SHA-256 object IDs, which the current archive/parquet exporter does not support", checkout.display()));
            }
            let report =
                format!("built-in HTTPS transport failed after {attempt} attempt(s): {error}");
            if !temporary && !object_format {
                return Err(format!(
                    "HTTPS {operation} failed for {}: {report}",
                    checkout.display()
                ));
            }
            return self.bundled(operation, remote, checkout).map_err(|e| {
                format!(
                    "HTTPS {operation} failed for {}: {report}; SDK Git fallback failed: {e}",
                    checkout.display()
                )
            });
        }
        unreachable!()
    }

    fn bundled(&self, operation: &str, remote: &str, checkout: &Path) -> Result<(), String> {
        if !public_http(remote) {
            return Err("expected an anonymous HTTP(S) remote".into());
        }
        #[cfg(target_os = "linux")]
        let mut cmd = {
        let root = self
            .sdk
            .join("engines")
            .canonicalize()
            .map_err(|e| format!("full SDK Git engine: {e}"))?;
        let mut cmd = super::super::lfs::engine_sandbox(&root);
        cmd.arg("--bind")
            .arg(checkout.canonicalize().map_err(|e| e.to_string())?)
            .arg("/work")
            .args([
                "--chdir",
                "/work",
                "--setenv",
                "GIT_CONFIG_NOSYSTEM",
                "1",
                "--setenv",
                "GIT_CONFIG_GLOBAL",
                "/dev/null",
                "--setenv",
                "GIT_TERMINAL_PROMPT",
                "0",
                "--setenv",
                "GIT_ALLOW_PROTOCOL",
                "http:https",
                "--setenv",
                "GIT_LFS_SKIP_SMUDGE",
                "1",
            ]);
        if let Some(ca) = std::env::var_os("SSL_CERT_FILE") {
            cmd.arg("--ro-bind")
                .arg(std::fs::canonicalize(ca).map_err(|e| e.to_string())?)
                .args(["/tmp/ca.pem", "--setenv", "GIT_SSL_CAINFO", "/tmp/ca.pem"]);
        }
        cmd.args([
            "--",
            "/usr/bin/timeout",
            "--kill-after=5",
            "900",
            "/usr/bin/git",
        ]);
        cmd
        };

        #[cfg(not(target_os = "linux"))]
        let private=tempfile::tempdir().map_err(|e|e.to_string())?;
        #[cfg(not(target_os = "linux"))]
        let mut cmd={
            let bin=self.sdk.join("backend/native/bin").canonicalize().map_err(|e|format!("SDK Git location: {e}"))?;
            let git=bin.join(if cfg!(windows) {"git.exe"} else {"git"});
            let mut command=std::process::Command::new(git);
            command.env_clear().current_dir(checkout)
                .env("PATH",&bin).env("HOME",private.path()).env("XDG_CONFIG_HOME",private.path())
                .env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL",private.path().join("no-global-config"))
                .env("GIT_TERMINAL_PROMPT","0").env("GIT_ALLOW_PROTOCOL","http:https")
                .env("GIT_LFS_SKIP_SMUDGE","1");
            #[cfg(windows)]
            if let Some(windows)=std::env::var_os("SystemRoot"){command.env("SystemRoot",windows);}
            if let Some(ca)=std::env::var_os("SSL_CERT_FILE") {
                command.env("GIT_SSL_CAINFO",std::fs::canonicalize(ca).map_err(|e|e.to_string())?);
                #[cfg(windows)]
                command.args(["-c","http.schannelUseSSLCAInfo=true"]);
            }
            command.arg("-c").arg(format!("core.hooksPath={}",private.path().display()));
            command.arg("-c").arg(format!("safe.directory={}",checkout.display()));
            command
        };
        #[cfg(target_os="linux")]
        cmd.args(["-c","core.hooksPath=/dev/null","-c","safe.directory=/work"]);
        cmd.args([
            "-c",
            "credential.helper=",
            "-c",
            "credential.interactive=never",
            "-c",
            "core.askPass=",
            "-c",
            "http.sslVerify=true",
            "-c",
            "http.followRedirects=false",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "fetch.recurseSubmodules=false",
        ]);
        // URL-specific repository settings take precedence over a generic HTTP key.
        cmd.args([
            "-c",
            &format!("http.{remote}.sslVerify=true"),
            "-c",
            &format!("http.{remote}.extraHeader="),
            "-c",
            &format!("http.{remote}.followRedirects=false"),
        ]);
        if operation == "clone" {
            cmd.args(["clone", "--", remote, "."]);
        } else {
            // Pin the URL and ref destination even if the local remote is edited while fetching.
            cmd.args([
                "fetch",
                "--prune",
                "--",
                remote,
                "+refs/heads/*:refs/remotes/origin/*",
            ]);
        }
        if self.quiet {
            cmd.stderr(Stdio::null());
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::null());
        #[cfg(target_os="linux")]
        let status=cmd.status().map_err(|e|e.to_string())?;
        #[cfg(not(target_os="linux"))]
        let status={
            let mut child=cmd.spawn().map_err(|e|e.to_string())?;
            let deadline=std::time::Instant::now()+Duration::from_secs(900);
            loop {
                if let Some(status)=child.try_wait().map_err(|e|e.to_string())? {break status;}
                if std::time::Instant::now()>=deadline {
                    let _=child.kill(); let _=child.wait();
                    return Err(format!("Git {operation} timed out"));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        };
        if status.success() {
            Ok(())
        } else {
            Err(format!("Git {operation} exited with {status}"))
        }
    }
}

pub fn rv_sha256_checkout(path: PathBuf) -> TaskFuture<Result<bool, String>> {
    Box::pin(worker(move || {
        let config = path.join(".git/config");
        if !config.is_file() {
            return Ok(false);
        }
        let cfg = git2::Config::open(&config).map_err(|e| e.to_string())?;
        Ok(cfg
            .get_string("extensions.objectformat")
            .is_ok_and(|value| value.eq_ignore_ascii_case("sha256")))
    }))
}
