//! Single-application display owned by the SDK. Qt LinuxFB drives a selected
//! console framebuffer directly. Offscreen snapshots use the same form renderer.
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex},
};
pub struct Window {
    _directory: Option<SocketDirectory>,
    child: Child,
    input: Mutex<ChildStdin>,
    output: Mutex<BufReader<ChildStdout>>,
}
impl Drop for Window {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
struct SocketDirectory {
    path: PathBuf,
    _lock: fs::File,
}
impl SocketDirectory {
    #[cfg(not(target_os = "linux"))]
    fn open(_: PathBuf, _: bool) -> io::Result<Self> {
        Err(io::Error::other("the SDK virtual desktop requires Linux"))
    }
    #[cfg(target_os = "linux")]
    fn open(path: PathBuf, recover: bool) -> io::Result<Self> {
        use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt};
        use std::os::unix::net::UnixStream;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        let stale = match builder.create(&path) {
            Ok(()) => false,
            Err(e) if recover && e.kind() == io::ErrorKind::AlreadyExists => true,
            Err(e) => return Err(e),
        };
        let lock = fs::OpenOptions::new()
            .read(true)
            .custom_flags(
                (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::DIRECTORY).bits() as i32,
            )
            .open(&path)?;
        let meta = lock.metadata()?;
        if meta.uid() != rustix::process::geteuid().as_raw() || meta.mode() & 0o077 != 0 {
            return Err(io::Error::other("display requires an owner-only directory"));
        }
        lock.try_lock().map_err(io::Error::other)?;
        if stale {
            let entries = fs::read_dir(&path)?.collect::<io::Result<Vec<_>>>()?;
            for entry in &entries {
                let name = entry.file_name();
                if (name != "display.sock" && name != "bus.sock") || !entry.file_type()?.is_socket()
                {
                    return Err(io::Error::other("display directory is in use"));
                }
                match UnixStream::connect(entry.path()) {
                    Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {}
                    _ => return Err(io::Error::other("display socket is in use")),
                }
            }
            for entry in entries {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(Self { path, _lock: lock })
    }
}
impl Drop for SocketDirectory {
    fn drop(&mut self) {
        #[cfg(unix)]
        use std::os::unix::fs::FileTypeExt;
        #[cfg(unix)]
        for name in ["display.sock", "bus.sock"] {
            let socket = self.path.join(name);
            if fs::symlink_metadata(&socket).is_ok_and(|m| m.file_type().is_socket()) {
                let _ = fs::remove_file(socket);
            }
        }
        let _ = fs::remove_dir(&self.path);
    }
}
pub type Session = Arc<Window>;
fn device(name: &str, prefix: &str) -> io::Result<()> {
    if !name
        .strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
    {
        return Err(io::Error::other(format!(
            "expected a numbered {prefix} device"
        )));
    }
    Ok(())
}
// D-Bus EXTERNAL authentication resolves the real UID inside the mount
// namespace. Provide an anonymous passwd entry without exposing host accounts.
#[cfg(target_os = "linux")]
fn session_identity(cmd: &mut Command) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    use std::os::{fd::AsRawFd, unix::process::CommandExt};
    let uid = rustix::process::geteuid().as_raw();
    let gid = rustix::process::getegid().as_raw();
    let mut passwd = tempfile::tempfile()?;
    writeln!(passwd, "desktop:x:{uid}:{gid}:SDK Desktop:/work:/bin/false")?;
    passwd.seek(SeekFrom::Start(0))?;
    cmd.arg("--ro-bind-data")
        .arg(passwd.as_raw_fd().to_string())
        .arg("/etc/passwd");
    // The inherited FD is consumed by bwrap. Other concurrent children retain
    // their usual close-on-exec behavior. fcntl is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            rustix::io::fcntl_setfd(&passwd, rustix::io::FdFlags::empty()).map_err(Into::into)
        });
    }
    Ok(())
}

fn command(
    sdk: PathBuf,
    layout: String,
    fb: &str,
    keyboard: &str,
    pointer: &str,
    directory: Option<&Path>,
) -> io::Result<Command> {
    let root = fs::canonicalize(sdk.join("engines"))?;
    let libs = root.join("usr/lib/x86_64-linux-gnu");
    let mut c = Command::new(libs.join("ld-linux-x86-64.so.2"));
    c.arg("--library-path")
        .arg(&libs)
        .arg(root.join("usr/bin/bwrap"))
        .env_clear()
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--ro-bind",
        ])
        .arg(&root)
        .args([
            "/",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/work",
            "--chdir",
            "/work",
            "--setenv",
            "HOME",
            "/work",
            "--setenv",
            "LANG",
            "C.UTF-8",
            "--setenv",
            "XDG_RUNTIME_DIR",
            "/work",
            "--setenv",
            "QT_QPA_FB_NO_LIBINPUT",
            "1",
            "--setenv",
            "QT_QPA_PLATFORM",
        ]);
    if let Some(dir) = directory {
        c.arg("xcb")
            .args(["--dir", "/work/session", "--bind"])
            .arg(dir)
            .arg("/work/session");
    } else if fb.is_empty() {
        if !keyboard.is_empty() || !pointer.is_empty() {
            return Err(io::Error::other("input devices require a framebuffer"));
        }
        c.arg("offscreen");
    } else {
        device(fb, "/dev/fb")?;
        c.arg(format!("linuxfb:fb={fb}"))
            .args(["--dev-bind", fb, fb]);
        if !keyboard.is_empty() || !pointer.is_empty() {
            c.args(["--dir", "/dev/input"]);
        }
        for (path, variable) in [
            (keyboard, "QT_QPA_EVDEV_KEYBOARD_PARAMETERS"),
            (pointer, "QT_QPA_EVDEV_MOUSE_PARAMETERS"),
        ] {
            if !path.is_empty() {
                device(path, "/dev/input/event")?;
                c.args(["--dev-bind", path, path, "--setenv", variable, path]);
            }
        }
    }
    #[cfg(target_os = "linux")]
    session_identity(&mut c)?;
    c.args([
        "--",
        "/usr/bin/python3",
        "-I",
        "-c",
        concat!(
            include_str!("desktop_tray.py"),
            "\n",
            include_str!("desktop.py")
        ),
        &layout,
    ]);
    Ok(c)
}
fn line(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = String::new();
    let n = reader.take(1 << 20).read_line(&mut line)?;
    if n == 0 {
        return Ok(None);
    }
    if !line.ends_with('\n') {
        return Err(io::Error::other("incomplete desktop event"));
    }
    Ok(Some(line))
}
pub fn rv_open(
    sdk: PathBuf,
    layout: String,
    fb: String,
    keyboard: String,
    pointer: String,
) -> TaskFuture<Result<Session, String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<Session> {
            if fb.is_empty() {
                return Err(io::Error::other("a framebuffer is required"));
            }
            let cmd = command(sdk, layout, &fb, &keyboard, &pointer, None)?;
            start(cmd, "interactive", None)
        })()
        .map_err(|e| e.to_string())
    }))
}
fn start(
    mut command: Command,
    mode: &str,
    directory: Option<SocketDirectory>,
) -> io::Result<Session> {
    let mut child = command
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let input = child.stdin.take().unwrap();
    let output = BufReader::new(child.stdout.take().unwrap());
    let window = Window {
        _directory: directory,
        child,
        input: Mutex::new(input),
        output: Mutex::new(output),
    };
    let ready = line(&mut *window.output.lock().unwrap())?.unwrap_or_default();
    if serde_json::from_str::<serde_json::Value>(&ready).ok()
        != Some(serde_json::json!({"ready":true}))
    {
        return Err(io::Error::other("SDK display failed to open"));
    }
    Ok(Arc::new(window))
}
pub fn rv_virtual(
    sdk: PathBuf,
    layout: String,
    dir: PathBuf,
) -> TaskFuture<Result<Session, String>> {
    virtual_session(sdk, layout, dir, false)
}
pub fn rv_resume_virtual(
    sdk: PathBuf,
    layout: String,
    dir: PathBuf,
) -> TaskFuture<Result<Session, String>> {
    virtual_session(sdk, layout, dir, true)
}
fn virtual_session(
    sdk: PathBuf,
    layout: String,
    dir: PathBuf,
    recover: bool,
) -> TaskFuture<Result<Session, String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<Session> {
            let directory = SocketDirectory::open(dir, recover)?;
            let absolute = fs::canonicalize(&directory.path)?;
            let cmd = command(sdk, layout, "", "", "", Some(&absolute))?;
            start(cmd, "virtual", Some(directory))
        })()
        .map_err(|e| e.to_string())
    }))
}
pub fn rv_next(session: Session) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || {
        line(&mut *session.output.lock().unwrap()).map_err(|e| e.to_string())
    }))
}
pub fn rv_update(
    session: Session,
    kind: String,
    first: String,
    second: String,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let mut input = session.input.lock().unwrap();
        let json = serde_json::to_string(&[kind, first, second]).map_err(|e| e.to_string())?;
        writeln!(input, "{json}").map_err(|e| e.to_string())
    }))
}
pub fn rv_snapshot(sdk: PathBuf, layout: String, file: PathBuf) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<()> {
            let output = command(sdk, layout, "", "", "", None)?
                .arg("snapshot")
                .output()?;
            if !output.status.success() || !output.stdout.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(io::Error::other(format!(
                    "SDK display capture failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                )));
            }
            let parent = file
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
            tmp.write_all(&output.stdout)?;
            tmp.persist(file)?;
            Ok(())
        })()
        .map_err(|e| e.to_string())
    }))
}
