//! Execute an explicitly requested program with its argument vector intact.
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
};
pub fn rv_read_text(
    program: PathBuf,
    args: RvList<String>,
    maximum: u64,
) -> TaskFuture<Result<String, String>> {
    let mut cmd = Command::new(program);
    cmd.args(args.elements());
    capture(cmd, maximum)
}

/// Use the SDK's shell for explicitly configured commands on full Linux installs.
pub fn rv_shell_text(
    sdk: PathBuf,
    script: String,
    maximum: u64,
) -> TaskFuture<Result<String, String>> {
    let root = sdk.join("engines");
    let libs = root.join("usr/lib/x86_64-linux-gnu");
    let shell = root.join("usr/bin/dash");
    let mut cmd = if cfg!(target_os = "linux") && shell.is_file() {
        let mut cmd = Command::new(libs.join("ld-linux-x86-64.so.2"));
        cmd.arg("--library-path").arg(libs).arg(shell).arg("-c");
        cmd
    } else if cfg!(windows) {
        let mut cmd = Command::new("cmd.exe");
        cmd.arg("/C");
        cmd
    } else {
        let mut cmd = Command::new("sh");
        cmd.arg("-c");
        cmd
    };
    cmd.arg(script);
    capture(cmd, maximum)
}
fn capture(mut cmd: Command, maximum: u64) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        let read = child
            .stdout
            .take()
            .expect("piped stdout")
            .take(maximum.saturating_add(1))
            .read_to_end(&mut data);
        if read.is_err() || data.len() as u64 > maximum {
            let _ = child.kill();
            let _ = child.wait();
            return Err("command output exceeds limit or cannot be read".into());
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("command failed ({status})"));
        }
        String::from_utf8(data).map_err(|e| e.to_string())
    }))
}

/// Stream an invocation of this installed executable with stdout and stderr
/// merged in arrival order. The reader retains at most 64 KiB from each line.
pub struct ChildOutput {
    child: std::process::Child,
    reader: std::io::BufReader<std::io::PipeReader>,
}
impl Drop for ChildOutput {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
pub type Invocation = std::sync::Arc<std::sync::Mutex<ChildOutput>>;
pub fn rv_start_self(args: RvList<PathBuf>) -> TaskFuture<Result<Invocation, String>> {
    Box::pin(async move {
        rv_start_program(std::env::current_exe().map_err(|e| e.to_string())?, args).await
    })
}
pub fn rv_start_program(
    program: PathBuf,
    args: RvList<PathBuf>,
) -> TaskFuture<Result<Invocation, String>> {
    Box::pin(worker(move || {
        let (reader, writer) = std::io::pipe().map_err(|e| e.to_string())?;
        let child = Command::new(program)
            .args(args.elements())
            .stdin(Stdio::null())
            .stderr(writer.try_clone().map_err(|e| e.to_string())?)
            .stdout(writer)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(std::sync::Arc::new(std::sync::Mutex::new(ChildOutput {
            child,
            reader: std::io::BufReader::new(reader),
        })))
    }))
}
pub fn rv_next_line(job: Invocation) -> TaskFuture<Result<Option<String>, String>> {
    use std::io::BufRead;
    Box::pin(worker(move || {
        let mut job = job.lock().unwrap();
        let mut data = Vec::new();
        let count = (&mut job.reader)
            .take(65536)
            .read_until(b'\n', &mut data)
            .map_err(|e| e.to_string())?;
        if count == 0 {
            return Ok(None);
        }
        if count == 65536 && data.last() != Some(&b'\n') {
            job.reader.skip_until(b'\n').map_err(|e| e.to_string())?;
            data.extend_from_slice(b" [truncated]");
        }
        Ok(Some(
            String::from_utf8_lossy(&data)
                .trim_end_matches(['\r', '\n'])
                .replace('\0', "\u{fffd}"),
        ))
    }))
}
pub fn rv_finish(job: Invocation) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        job.lock()
            .unwrap()
            .child
            .wait()
            .map(|status| status.code().unwrap_or(1) as u64)
            .map_err(|e| e.to_string())
    }))
}

/// Launch another invocation of the installed program without attaching it
/// to the caller's terminal. Both output streams go to a private append log.
pub fn rv_background_self(
    arguments: rustv_std::RvList<std::path::PathBuf>,
    log: std::path::PathBuf,
    rotate_bytes: u64,
) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        #[cfg(target_os = "linux")]
        {
            use std::fs::{self, File, OpenOptions, Permissions};
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            use std::os::unix::process::CommandExt;
            let dir = log.parent().ok_or("log file needs a parent directory")?;
            super::local_socket::private_directory(dir).map_err(|e| e.to_string())?;
            let lock = File::open(dir).map_err(|e| e.to_string())?;
            lock.lock().map_err(|e| e.to_string())?;
            if let Ok(metadata) = fs::symlink_metadata(&log) {
                if !metadata.file_type().is_file() {
                    return Err("expected a regular log file".into());
                }
                if rotate_bytes != 0 && metadata.len() > rotate_bytes {
                    let mut backup = log.as_os_str().to_owned();
                    backup.push(".1");
                    fs::rename(&log, backup).map_err(|e| e.to_string())?;
                }
            }
            let output = OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
                .open(&log)
                .map_err(|e| e.to_string())?;
            if !output.metadata().map_err(|e| e.to_string())?.is_file() {
                return Err("expected a regular log file".into());
            }
            output
                .set_permissions(Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
            let mut child =
                std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
            child
                .args(arguments.elements())
                .stdin(std::process::Stdio::null())
                .stdout(output.try_clone().map_err(|e| e.to_string())?)
                .stderr(output);
            // setsid is async-signal-safe and performs no allocations.
            unsafe {
                child.pre_exec(|| rustix::process::setsid().map(|_| ()).map_err(Into::into));
            }
            let mut launched = child.spawn().map_err(|e| e.to_string())?;
            let pid = u64::from(launched.id());
            std::thread::spawn(move || {
                let _ = launched.wait();
            });
            Ok(pid)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (arguments, log, rotate_bytes);
            Err("detached self invocation requires Linux".into())
        }
    }))
}

pub async fn rv_executable() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}
pub struct LineChild {
    child: std::process::Child,
    stdout: std::io::BufReader<std::process::ChildStdout>,
    stdin: Option<std::process::ChildStdin>,
}
impl Drop for LineChild {
    fn drop(&mut self) {
        self.stdin.take();
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
pub type Duplex = std::sync::Arc<std::sync::Mutex<LineChild>>;
pub fn rv_pipe_self(args: RvList<PathBuf>) -> TaskFuture<Result<Duplex, String>> {
    Box::pin(worker(move || {
        let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .args(args.elements())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| e.to_string())?;
        let stdin = child.stdin.take();
        let stdout =
            std::io::BufReader::new(child.stdout.take().ok_or("failed to open child output")?);
        Ok(std::sync::Arc::new(std::sync::Mutex::new(LineChild {
            child,
            stdin,
            stdout,
        })))
    }))
}
pub fn rv_pipe_write(job: Duplex, line: String) -> TaskFuture<Result<(), String>> {
    use std::io::Write;
    Box::pin(worker(move || {
        let mut job = job.lock().map_err(|e| e.to_string())?;
        let stdin = job.stdin.as_mut().ok_or("child stdin closed")?;
        writeln!(stdin, "{line}")
            .and_then(|_| stdin.flush())
            .map_err(|e| e.to_string())
    }))
}
pub fn rv_pipe_read(job: Duplex) -> TaskFuture<Result<Option<String>, String>> {
    use std::io::BufRead;
    Box::pin(worker(move || {
        let mut line = String::new();
        let mut job = job.lock().map_err(|e| e.to_string())?;
        let size = job.stdout.read_line(&mut line).map_err(|e| e.to_string())?;
        Ok((size != 0).then_some(line))
    }))
}
pub fn rv_pipe_wait(job: Duplex) -> TaskFuture<Result<bool, String>> {
    Box::pin(worker(move || {
        let mut job = job.lock().map_err(|e| e.to_string())?;
        job.stdin.take();
        job.child
            .wait()
            .map(|status| status.success())
            .map_err(|e| e.to_string())
    }))
}

#[derive(Clone)]
pub struct CapturedOutput {
    pub p_success: bool,
    pub p_stdout: String,
    pub p_stderr: String,
}
pub fn rv_capture_command(
    program: PathBuf,
    args: RvList<String>,
) -> TaskFuture<Result<CapturedOutput, String>> {
    Box::pin(worker(move || {
        let output = Command::new(program)
            .args(args.elements())
            .output()
            .map_err(|e| e.to_string())?;
        Ok(CapturedOutput {
            p_success: output.status.success(),
            p_stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            p_stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }))
}
pub fn rv_run_inherited(
    program: PathBuf,
    args: RvList<String>,
) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || {
        let status = Command::new(program)
            .args(args.elements())
            .status()
            .map_err(|e| e.to_string())?;
        Ok((!status.success()).then(|| status.to_string()))
    }))
}
