//! SDK-owned per-user timer. Each installation owns one worker and preserves its original argv and cwd.
use super::private_state::{data_home, directory, lockfile, publish};
use rustv_std::{RvList, prelude::TaskFuture, worker};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, PartialEq)]
struct Job {
    executable: PathBuf,
    cwd: PathBuf,
    args: Vec<PathBuf>,
    first: u64,
    interval: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    login_entry: Option<PathBuf>,
}
fn location(name: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.len() > 100
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(io::Error::other("invalid SDK timer name"));
    }
    let root = data_home()?.join("rustv/services").join(name);
    directory(&root)?;
    Ok(root)
}
fn load(root: &Path) -> io::Result<Job> {
    Ok(serde_json::from_slice(&fs::read(
        root.join("schedule.json"),
    )?)?)
}
fn running(root: &Path) -> io::Result<bool> {
    match lockfile(root.join("worker.lock"))?.try_lock() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}
#[cfg(unix)]
fn await_worker(mut pipe: std::process::ChildStdout) -> io::Result<()> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let deadline = Instant::now() + Duration::from_secs(10);
    for expected in b"ready\n" {
        loop {
            let wait: Timespec = deadline
                .saturating_duration_since(Instant::now())
                .try_into()
                .map_err(io::Error::other)?;
            match poll(&mut [PollFd::new(&pipe, PollFlags::IN)], Some(&wait)) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "timer worker startup timed out",
                    ));
                }
                Err(rustix::io::Errno::INTR) => continue,
                Err(e) => return Err(e.into()),
                Ok(_) => break,
            }
        }
        let mut byte = [0];
        pipe.read_exact(&mut byte)?;
        if byte[0] != *expected {
            return Err(io::Error::other("invalid timer worker handshake"));
        }
    }
    Ok(())
}
#[cfg(windows)]
fn await_worker(mut pipe:std::process::ChildStdout)->io::Result<()> {
    let (sender,receiver)=std::sync::mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut bytes=[0;6];
        let result=pipe.read_exact(&mut bytes).and_then(|_| if &bytes==b"ready\n" {Ok(())} else {Err(io::Error::other("invalid worker handshake"))});
        let _=sender.send(result);
    });
    receiver.recv_timeout(Duration::from_secs(10)).map_err(io::Error::other)?
}
fn start(root: &Path, name: &str, entry: &str) -> io::Result<()> {
    let job = load(root)?;
    if running(root)? {
        return Ok(());
    }
    let mut command = Command::new(job.executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let mut child = command.arg(entry)
        .arg(name)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    if let Err(e) = await_worker(child.stdout.take().unwrap()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::other(format!(
            "SDK timer worker failed to start: {e}"
        )));
    }
    Ok(())
}
fn exclusive(root: &Path) -> io::Result<File> {
    let lock = lockfile(root.join("control.lock"))?;
    lock.lock()?;
    Ok(lock)
}
#[cfg(not(any(windows,target_os="macos")))]
fn login_path(name: &str) -> io::Result<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".config"))
                .filter(|p| p.is_absolute())
        })
        .ok_or_else(|| {
            io::Error::other("desktop login startup requires an absolute config directory")
        })?;
    Ok(config
        .join("autostart")
        .join(format!("rustv-{name}.desktop")))
}
#[cfg(not(any(windows,target_os="macos")))]
fn desktop_arg(value: &std::ffi::OsStr) -> io::Result<String> {
    let value = value
        .to_str()
        .ok_or_else(|| io::Error::other("login command must be UTF-8"))?;
    if value.chars().any(char::is_control) {
        return Err(io::Error::other(
            "login command contains a control character",
        ));
    }
    let mut quoted = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '$' | '\x60' => {
                quoted.push_str("\\\\");
                quoted.push(ch);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    Ok(quoted)
}
#[cfg(unix)]
fn login_file(path: &Path, name: &str) -> io::Result<Option<Vec<u8>>> {
    use std::os::unix::fs::MetadataExt;
    let meta = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    if !meta.is_file() || meta.uid() != rustix::process::geteuid().as_raw() || meta.len() > 65536 {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "invalid existing login entry",
        ));
    }
    let data = fs::read(path)?;
    #[cfg(target_os="macos")]
    let marker=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- RustV timer {name} -->\n");
    #[cfg(not(target_os="macos"))]
    let marker=format!("[Desktop Entry]\nX-RustV-Timer={name}\n");
    if !data.starts_with(marker.as_bytes()) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "an unrelated desktop login entry already exists",
        ));
    }
    Ok(Some(data))
}
fn remove_login(path: &Path, name: &str) -> io::Result<()> {
    let owned = match login_file(path, name) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        result => result?,
    };
    if owned.is_some() {
        fs::remove_file(path)?;
        #[cfg(unix)]
        File::open(path.parent().unwrap())?.sync_all()?;
    }
    Ok(())
}
#[cfg(not(any(target_os="macos",windows)))]
fn login_program(root: &Path, executable: &Path) -> io::Result<PathBuf> {
    // Desktop-entry implementations resolve the executable before expanding
    // percent escapes. Keep a stable path for names the format cannot encode.
    if executable
        .to_str()
        .is_some_and(|name| !name.contains(['%', '=']) && !name.chars().any(char::is_control))
    {
        return Ok(executable.to_owned());
    }
    let link = root.join("login-program");
    let temp = tempfile::tempdir_in(root)?;
    let new = temp.path().join("link");
    std::os::unix::fs::symlink(executable, &new)?;
    fs::rename(new, &link)?;
    Ok(link)
}
#[cfg(unix)]
fn prepare_login(path:&Path)->io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt,MetadataExt};
    let parent=path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(parent)?;
    let meta=fs::symlink_metadata(parent)?;
    if !meta.is_dir()||meta.uid()!=rustix::process::geteuid().as_raw(){return Err(io::Error::other("login directory must belong to the current user"));}
    Ok(())
}
#[cfg(not(any(windows,target_os="macos")))]
fn login_contents(root:&Path,executable:&Path,name:&str,args:RvList<PathBuf>)->io::Result<Vec<u8>> {
    let mut command=vec![desktop_arg(login_program(root,executable)?.as_os_str())?];
    for arg in args.elements(){command.push(desktop_arg(arg.as_os_str())?);}
    Ok(format!("[Desktop Entry]\nX-RustV-Timer={name}\nType=Application\nName=RustV {name} timer\nTerminal=false\nExec={}\n",command.join(" ")).into_bytes())
}
#[cfg(target_os="macos")]
fn login_path(name:&str)->io::Result<PathBuf>{
    let home=std::env::var_os("HOME").map(PathBuf::from).filter(|p|p.is_absolute())
        .ok_or_else(||io::Error::other("LaunchAgent installation requires an absolute HOME"))?;
    Ok(home.join("Library/LaunchAgents").join(format!("org.rustv.{name}.plist")))
}
#[cfg(target_os="macos")]
fn login_contents(_: &Path,exe:&Path,name:&str,args:RvList<PathBuf>)->io::Result<Vec<u8>>{
    let mut body=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- RustV timer {name} -->\n<plist version=\"1.0\"><dict><key>Label</key><string>org.rustv.{name}</string><key>RunAtLoad</key><true/><key>ProgramArguments</key><array>");
    for arg in std::iter::once(exe.to_path_buf()).chain(args.elements()){
        let text=arg.to_str().filter(|s|!s.chars().any(char::is_control)).ok_or_else(||io::Error::other("invalid LaunchAgent argument"))?;
        body.push_str("<string>");body.push_str(&text.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;"));body.push_str("</string>");
    }
    body.push_str("</array></dict></plist>\n");Ok(body.into_bytes())
}
#[cfg(windows)]
#[path="service_windows_login.rs"]
mod windows_login;
#[cfg(windows)]
use windows_login::{login_file, login_path, prepare_login, login_contents};
pub fn rv_install(
    name: String,
    entry: String,
    args: RvList<PathBuf>,
    first: u64,
    interval: u64,
) -> TaskFuture<Result<(), String>> {
    install(name, entry, args, first, interval, None)
}
pub fn rv_install_on_login(
    name: String,
    entry: String,
    args: RvList<PathBuf>,
    first: u64,
    interval: u64,
    login_args: RvList<PathBuf>,
) -> TaskFuture<Result<(), String>> {
    install(name, entry, args, first, interval, Some(login_args))
}
fn install(
    name: String,
    entry: String,
    args: RvList<PathBuf>,
    first: u64,
    interval: u64,
    login_args: Option<RvList<PathBuf>>,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<()> {
            if interval == 0 || interval > 31_536_000 || first > 31_536_000 {
                return Err(io::Error::other("invalid timer interval"));
            }
            let root = location(&name)?;
            let _guard = exclusive(&root)?;
            let previous = match load(&root) {
                Ok(job) => Some(job),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            let job = Job {
                executable: std::env::current_exe()?,
                cwd: std::env::current_dir()?,
                args: args.elements().collect(),
                first,
                interval,
                login_entry: login_args.as_ref().map(|_| login_path(&name)).transpose()?,
            };
            let schedule = root.join("schedule.json");
            let mut previous_entry = None;
            if let (Some(path), Some(args)) = (&job.login_entry, login_args) {
                prepare_login(path)?;
                previous_entry = login_file(path, &name)?;
                let data=login_contents(&root,&job.executable,&name,args)?;
                publish(path,&data)?;
            }
            let result = publish(&schedule, &serde_json::to_vec(&job)?).and_then(|_| start(&root,&name,&entry));
            if let Err(error) = result {
                if let Some(old) = previous {
                    publish(&schedule, &serde_json::to_vec(&old)?)?;
                    #[cfg(not(any(windows,target_os="macos")))]
                    if old.login_entry.is_some() {login_program(&root,&old.executable)?;}
                }
                else if schedule.exists() {fs::remove_file(&schedule)?;}
                if let Some(path) = &job.login_entry {
                    if let Some(old) = previous_entry {publish(path,&old)?;}
                    else {remove_login(path,&name)?;}
                }
                return Err(error);
            }
            if let Some(old) = previous.and_then(|job| job.login_entry) {
                if Some(&old) != job.login_entry.as_ref() {remove_login(&old, &name)?;}
            }
            Ok(())
        })()
        .map_err(|e| e.to_string())
    }))
}
pub fn rv_start(name: String, entry: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<()> {
            let root = location(&name)?;
            let _guard = exclusive(&root)?;
            start(&root, &name, &entry)
        })()
        .map_err(|e| e.to_string())
    }))
}
pub fn rv_status(name: String) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<String> {
            let root = location(&name)?;
            let _guard = exclusive(&root)?;
            match load(&root) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok("not installed".into()),
                Err(e) => Err(e),
                Ok(job) => Ok(format!(
                    "{} (every {} seconds)",
                    if running(&root)? { "active" } else { "stopped" },
                    job.interval
                )),
            }
        })()
        .map_err(|e| e.to_string())
    }))
}
pub fn rv_remove(name: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        (|| -> io::Result<()> {
            let root = location(&name)?;
            let _guard = exclusive(&root)?;
            if let Ok(job) = load(&root) {
                if let Some(path) = job.login_entry {
                    remove_login(&path, &name)?;
                }
            }
            let link = root.join("login-program");
            if link.is_symlink() {
                fs::remove_file(link)?;
            }
            match fs::remove_file(root.join("schedule.json")) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                #[cfg(unix)]
                Ok(()) => File::open(root)?.sync_all(),
                #[cfg(windows)]
                Ok(()) => Ok(()),
                Err(e) => Err(e),
            }
        })()
        .map_err(|e| e.to_string())
    }))
}
fn supervise(name: &str) -> io::Result<()> {
    let root = location(name)?;
    let lease = lockfile(root.join("worker.lock"))?;
    lease.try_lock().map_err(io::Error::other)?;
    let mut job = load(&root)?;
    #[cfg(unix)]
    rustix::process::setsid()?;
    io::stdout().write_all(b"ready\n")?;
    io::stdout().flush()?;
    let mut due = Instant::now() + Duration::from_secs(job.first);
    loop {
        // Serializing the decision to spawn with remove means no new job can
        // start after remove returns. A running sync may finish its transaction.
        let guard = exclusive(&root)?;
        match load(&root) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                drop(lease);
                return Ok(());
            }
            Err(e) => return Err(e),
            Ok(new) if new != job => {
                job = new;
                due = Instant::now() + Duration::from_secs(job.first);
            }
            _ => {}
        }
        if Instant::now() >= due {
            due = Instant::now() + Duration::from_secs(job.interval);
            let child = Command::new(&job.executable)
                .args(&job.args)
                .current_dir(&job.cwd)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .stdout(Stdio::null())
                .spawn();
            drop(guard);
            let result = child.and_then(|mut p| p.wait());
            let status = match result {
                Ok(status) => status.to_string(),
                Err(err) => err.to_string(),
            };
            publish(&root.join("last-run"), status.as_bytes())?;
        } else {
            drop(guard);
            thread::sleep(
                due.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(250)),
            );
        }
    }
}
pub fn rv_serve(name: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || supervise(&name).map_err(|e| e.to_string())))
}
