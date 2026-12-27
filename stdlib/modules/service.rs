// SPDX-License-Identifier: GPL-3.0-only
//! SDK-owned per-user timer. Each installation owns one worker and preserves its original argv and cwd.
use super::private_state::{data_home, directory, lockfile, publish};
use crate::json_scan::rustv as json;
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

include!(concat!(env!("RUSTV_CORE_DIR"), "/service.rs"));
use rustv::rv__Job as Job;

fn native(path: &Path) -> io::Result<String> {
    path.to_str()
        .map(String::from)
        .ok_or_else(|| io::Error::other("timer paths must be UTF-8"))
}

fn load(root: &Path) -> io::Result<Option<Job>> {
    let bytes = match fs::read(root.join("schedule.json")) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let schedule = json::rv__timer_decode(bytes.into()).map_err(io::Error::other)?;
    rustv::rv__validate(schedule.p_first, schedule.p_interval).map_err(io::Error::other)?;
    Ok(Some(Job {
        p_executable: schedule.p_executable,
        p_cwd: schedule.p_cwd,
        p_args: rustv::RvList::from_shared(schedule.p_args.into_shared()),
        p_first: schedule.p_first,
        p_interval: schedule.p_interval,
        p_login: schedule.p_login,
    }))
}

fn problem(error: io::Error) -> String {
    error.to_string()
}

mod host {
    use super::*;
    use std::sync::{Arc, OnceLock};

    pub(super) fn rv_directory(name: String) -> Result<PathBuf, String> {
        let root = data_home()
            .map_err(problem)?
            .join("rustv/services")
            .join(name);
        directory(&root).map_err(problem)?;
        Ok(root)
    }

    pub(super) fn rv_exclusive<T>(
        root: PathBuf,
        operation: impl Fn() -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = exclusive(&root).map_err(problem)?;
        operation()
    }

    pub(super) fn rv_current(root: PathBuf) -> Result<Option<Job>, String> {
        load(&root).map_err(problem)
    }

    pub(super) fn rv_prepare(
        name: String,
        args: rustv::RvList<PathBuf>,
        first: u64,
        interval: u64,
        login: bool,
    ) -> Result<Job, String> {
        (|| -> io::Result<Job> {
            let args = args
                .elements()
                .map(|arg| native(&arg))
                .collect::<io::Result<Vec<_>>>()?;
            Ok(Job {
                p_executable: native(&std::env::current_exe()?)?,
                p_cwd: native(&std::env::current_dir()?)?,
                p_args: rustv::RvList::new(args),
                p_first: first,
                p_interval: interval,
                p_login: if login {
                    Some(native(&login_path(&name)?)?)
                } else {
                    None
                },
            })
        })()
        .map_err(problem)
    }

    pub(super) fn rv_save(root: PathBuf, job: Job) -> Result<(), String> {
        let data = json::rv__timer_encode(json::rv__Schedule {
            p_executable: job.p_executable,
            p_cwd: job.p_cwd,
            p_args: json::RvList::from_shared(job.p_args.into_shared()),
            p_first: job.p_first,
            p_interval: job.p_interval,
            p_login: job.p_login,
        });
        publish(&root.join("schedule.json"), data.as_bytes()).map_err(problem)
    }

    pub(super) fn rv_erase(root: PathBuf) -> Result<(), String> {
        match fs::remove_file(root.join("schedule.json")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            #[cfg(unix)]
            Ok(()) => File::open(root).and_then(|file| file.sync_all()),
            #[cfg(windows)]
            Ok(()) => Ok(()),
            Err(e) => Err(e),
        }
        .map_err(problem)
    }

    pub(super) fn rv_running(root: PathBuf) -> Result<bool, String> {
        running(&root).map_err(problem)
    }

    pub(super) fn rv_launch(name: String, entry: String, executable: String) -> Result<(), String> {
        start(&executable, &name, &entry).map_err(problem)
    }

    pub(super) fn rv_add_login(
        root: PathBuf,
        name: String,
        executable: String,
        file: String,
        args: rustv::RvList<PathBuf>,
    ) -> Result<Option<Arc<[u8]>>, String> {
        let path = Path::new(&file);
        prepare_login(path).map_err(problem)?;
        let saved = login_file(path, &name).map_err(problem)?;
        let data = login_contents(
            &root,
            Path::new(&executable),
            &name,
            RvList::from_shared(args.into_shared()),
        )
        .map_err(problem)?;
        publish(path, &data).map_err(problem)?;
        Ok(saved.map(Arc::from))
    }

    pub(super) fn rv_remove_login(name: String, file: String) -> Result<(), String> {
        remove_login(Path::new(&file), &name).map_err(problem)
    }

    pub(super) fn rv_restore_login(file: String, data: Arc<[u8]>) -> Result<(), String> {
        publish(Path::new(&file), &data).map_err(problem)
    }

    pub(super) fn rv_reset_link(root: PathBuf, executable: Option<String>) -> Result<(), String> {
        if let Some(_path) = executable {
            #[cfg(not(any(windows, target_os = "macos")))]
            login_program(&root, Path::new(&_path)).map_err(problem)?;
        } else {
            let link = root.join("login-program");
            if link.is_symlink() {
                fs::remove_file(link).map_err(problem)?;
            }
        }
        Ok(())
    }

    pub(super) fn rv_lease(
        root: PathBuf,
        operation: impl Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        let lock = lockfile(root.join("worker.lock")).map_err(problem)?;
        lock.try_lock().map_err(|e| e.to_string())?;
        operation()
    }

    pub(super) fn rv_ready() -> Result<(), String> {
        #[cfg(unix)]
        rustix::process::setsid().map_err(|e| e.to_string())?;
        crate::io::write_message(&mut io::stdout().lock(), &rustv::rv__worker_ready())
    }

    pub(super) fn rv_clock() -> u64 {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as u64
    }

    pub(super) fn rv_pause(nanos: u64) {
        thread::sleep(Duration::from_nanos(nanos));
    }

    pub(super) fn rv_step(
        root: PathBuf,
        job: Job,
        due: u64,
    ) -> Result<Option<rustv::rv__Step>, String> {
        let guard = exclusive(&root).map_err(problem)?;
        let Some(next) = load(&root).map_err(problem)? else {
            return Ok(None);
        };
        let step = rustv::rv__plan(job, due, next, rv_clock());
        if step.p_launch {
            // Removing the schedule cannot race this spawn. Waiting for
            // a running child must never delay a remove or reinstall.
            let job = &step.p_job;
            let child = Command::new(&job.p_executable)
                .args(job.p_args.elements())
                .current_dir(&job.p_cwd)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .stdout(Stdio::null())
                .spawn();
            drop(guard);
            let status = match child.and_then(|mut child| child.wait()) {
                Ok(status) => status.to_string(),
                Err(error) => error.to_string(),
            };
            publish(&root.join("last-run"), status.as_bytes()).map_err(problem)?;
        }
        Ok(Some(step))
    }
}

fn running(root: &Path) -> io::Result<bool> {
    match lockfile(root.join("worker.lock"))?.try_lock() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}
use rustv::rv__WorkerByte as WorkerByte;

fn worker_byte(pipe: &mut std::process::ChildStdout) -> Result<WorkerByte, String> {
    let mut byte = [0];
    pipe.read_exact(&mut byte).map_err(problem)?;
    Ok(WorkerByte::v_Received(byte[0].into()))
}

#[cfg(unix)]
fn worker_input(mut pipe: std::process::ChildStdout) -> impl FnMut(u64) -> Result<WorkerByte, String> {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    move |nanos| {
        let wait: Timespec = Duration::from_nanos(nanos).try_into().map_err(|_| "invalid wait")?;
        match poll(&mut [PollFd::new(&pipe, PollFlags::IN)], Some(&wait)) {
            Ok(0) => Ok(WorkerByte::v_Timeout),
            Err(rustix::io::Errno::INTR) => Ok(WorkerByte::v_Interrupted),
            Err(e) => Err(problem(e.into())),
            Ok(_) => worker_byte(&mut pipe),
        }
    }
}

#[cfg(windows)]
fn worker_input(mut pipe: std::process::ChildStdout) -> impl FnMut(u64) -> Result<WorkerByte, String> {
    use std::sync::mpsc::{sync_channel, RecvTimeoutError};
    let (sender, receiver) = sync_channel(1);
    thread::spawn(move || {
        for _ in rustv::rv__worker_ready().bytes() {
            let input = worker_byte(&mut pipe);
            let failed = input.is_err();
            if sender.send(input).is_err() || failed {
                break;
            }
        }
    });
    move |nanos| match receiver.recv_timeout(Duration::from_nanos(nanos)) {
        Ok(input) => input,
        Err(RecvTimeoutError::Timeout) => Ok(WorkerByte::v_Timeout),
        Err(error) => Err(error.to_string()),
    }
}

fn await_worker(pipe: std::process::ChildStdout) -> Result<(), String> {
    let start = Instant::now();
    rustv::rv__worker_handshake(|| start.elapsed().as_nanos() as u64, worker_input(pipe))
}

fn start(executable: &str, name: &str, entry: &str) -> io::Result<()> {
    let mut command = Command::new(executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .arg(entry)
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
#[cfg(not(any(windows, target_os = "macos")))]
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
    let marker = rustv::rv__marker(name.to_owned(), cfg!(target_os = "macos"));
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
#[cfg(not(any(target_os = "macos", windows)))]
fn login_program(root: &Path, executable: &Path) -> io::Result<PathBuf> {
    // Desktop-entry implementations resolve the executable before expanding
    // percent escapes. Keep a stable path for names the format cannot encode.
    if executable
        .to_str()
        .is_some_and(|name| rustv::rv__direct(name.to_owned()))
    {
        return Ok(executable.to_owned());
    }
    let link = root.join("login-program");
    let temp = rustv_temp::Entry::directory(root, ".tmp")?;
    let new = temp.path().join("link");
    std::os::unix::fs::symlink(executable, &new)?;
    fs::rename(new, &link)?;
    Ok(link)
}
#[cfg(unix)]
fn prepare_login(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)?;
    let meta = fs::symlink_metadata(parent)?;
    if !meta.is_dir() || meta.uid() != rustix::process::geteuid().as_raw() {
        return Err(io::Error::other(
            "login directory must belong to the current user",
        ));
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn login_path(name: &str) -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("LaunchAgent installation requires an absolute HOME"))?;
    Ok(home
        .join("Library/LaunchAgents")
        .join(format!("org.rustv.{name}.plist")))
}
#[cfg(unix)]
fn login_contents(
    _root: &Path,
    executable: &Path,
    name: &str,
    args: RvList<PathBuf>,
) -> io::Result<Vec<u8>> {
    let args = args
        .elements()
        .map(|arg| native(&arg))
        .collect::<io::Result<Vec<_>>>()?;
    #[cfg(not(target_os = "macos"))]
    let program = login_program(_root, executable)?;
    #[cfg(target_os = "macos")]
    let program = executable.to_path_buf();
    let mut argv = vec![native(&program)?];
    argv.extend(args);
    let file = rustv::rv__login_file(
        name.to_owned(),
        rustv::RvList::new(argv),
        cfg!(target_os = "macos"),
    )
    .map_err(io::Error::other)?;
    Ok(file.into_bytes())
}
#[cfg(windows)]
#[path = "platform/service_windows_login.rs"]
mod windows_login;
#[cfg(windows)]
use windows_login::{login_contents, login_file, login_path, prepare_login};

pub fn rv_install(
    name: String,
    entry: String,
    args: RvList<PathBuf>,
    first: u64,
    interval: u64,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        rustv::rv_install(
            name,
            entry,
            rustv::RvList::from_shared(args.into_shared()),
            first,
            interval,
        )
    }))
}

pub fn rv_install_on_login(
    name: String,
    entry: String,
    args: RvList<PathBuf>,
    first: u64,
    interval: u64,
    login_args: RvList<PathBuf>,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        rustv::rv_install_on_login(
            name,
            entry,
            rustv::RvList::from_shared(args.into_shared()),
            first,
            interval,
            rustv::RvList::from_shared(login_args.into_shared()),
        )
    }))
}

pub fn rv_start(name: String, entry: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || rustv::rv_start(name, entry)))
}

pub fn rv_status(name: String) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || rustv::rv_status(name)))
}

pub fn rv_remove(name: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || rustv::rv_remove(name)))
}

pub fn rv_serve(name: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || rustv::rv_serve(name)))
}
