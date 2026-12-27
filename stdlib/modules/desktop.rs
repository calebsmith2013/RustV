//! Single-application display owned by the SDK. Qt LinuxFB drives a selected
//! console framebuffer directly. Offscreen snapshots use the same form renderer.
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex},
};
include!(concat!(env!("RUSTV_CORE_DIR"), "/desktop.rs"));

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
        use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt};
        use std::os::unix::net::UnixStream;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        let stale = match builder.create(&path) {
            Ok(()) => false,
            Err(e) if recover && e.kind() == io::ErrorKind::AlreadyExists => true,
            Err(e) => return Err(e),
        };
        let lock = rustv_std::unix::open_folder(&path)?;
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
// D-Bus EXTERNAL authentication resolves the real UID inside the mount
// namespace. Provide an anonymous passwd entry without exposing host accounts.
#[cfg(target_os = "linux")]
fn session_identity(cmd: &mut Command) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    use std::os::{fd::AsRawFd, unix::process::CommandExt};
    let uid = rustix::process::geteuid().as_raw();
    let gid = rustix::process::getegid().as_raw();
    let mut passwd = rustv_temp::anonymous()?;
    let account = format!("desktop:x:{uid}:{gid}:SDK Desktop:/work:/bin/false\n");
    crate::io::write_buffer(&mut passwd, account.as_bytes())?;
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
    display: rustv::rv__Display,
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
            &display.p_platform,
        ])
        .args(display.p_devices.into_vec());
    if let Some(dir) = directory {
        c.args(["--dir", "/work/session", "--bind"])
            .arg(dir)
            .arg("/work/session");
    }
    #[cfg(target_os = "linux")]
    session_identity(&mut c)?;
    c.args([
        "--",
        "/usr/bin/python3",
        "-I",
        "-c",
        concat!(
            include_str!("platform/desktop_tray.py"),
            "\n",
            include_str!("platform/desktop.py")
        ),
        &layout,
        &display.p_mode,
    ]);
    Ok(c)
}
fn line(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let line = crate::io::line_bytes(reader, rustv::rv__event_limit())?;
    rustv::rv_next(line).map_err(io::Error::other)
}
pub fn rv_open(
    sdk: PathBuf,
    layout: String,
    fb: String,
    keyboard: String,
    pointer: String,
) -> TaskFuture<Result<Session, String>> {
    Box::pin(worker(move || {
        let display = rustv::rv_open(fb, keyboard, pointer)?;
        let cmd = command(sdk, layout, display, None).map_err(|e| e.to_string())?;
        start(cmd, None).map_err(|e| e.to_string())
    }))
}
fn start(
    mut command: Command,
    directory: Option<SocketDirectory>,
) -> io::Result<Session> {
    let mut child = command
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
    if !crate::json_scan::rustv::rv__display_ready(ready, crate::json_scan::rustv::rv_parse) {
        return Err(io::Error::other("SDK display failed to open"));
    }
    Ok(Arc::new(window))
}
pub fn rv_virtual(
    sdk: PathBuf,
    layout: String,
    dir: PathBuf,
) -> TaskFuture<Result<Session, String>> {
    virtual_session(sdk, layout, dir, rustv::rv_virtual())
}
pub fn rv_resume_virtual(
    sdk: PathBuf,
    layout: String,
    dir: PathBuf,
) -> TaskFuture<Result<Session, String>> {
    virtual_session(sdk, layout, dir, rustv::rv_resume_virtual())
}
fn virtual_session(
    sdk: PathBuf,
    layout: String,
    dir: PathBuf,
    display: rustv::rv__Display,
) -> TaskFuture<Result<Session, String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<Session> {
            let directory = SocketDirectory::open(dir, display.p_recover)?;
            let absolute = fs::canonicalize(&directory.path)?;
            let cmd = command(sdk, layout, display, Some(&absolute))?;
            start(cmd, Some(directory))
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
        rustv::rv_update(kind, first, second, crate::json_scan::rustv::rv__display_line, |line| {
            crate::io::write_span(&mut *input, line.as_bytes())
        })
    }))
}
pub fn rv_snapshot(sdk: PathBuf, layout: String, file: PathBuf) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let output = command(sdk, layout, rustv::rv__offscreen(), None)
            .and_then(|mut cmd| cmd.output())
            .map_err(|e| e.to_string())?;
        let prefix = output.stdout.iter().take(8).copied().map(u64::from).collect();
        rustv::rv_snapshot(
            output.status.success(),
            rustv::RvList::new(prefix),
            || String::from_utf8_lossy(&output.stderr).into_owned(),
            || publish(&file, &output.stdout).map_err(|e| e.to_string()),
        )
    }))
}

fn publish(file: &Path, data: &[u8]) -> io::Result<()> {
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = rustv_temp::NamedFile::new_in(parent)?;
    crate::io::write_buffer(&mut tmp, data)?;
    tmp.persist(file)?;
    Ok(())
}
