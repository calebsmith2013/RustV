// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::worker;
use std::{
    fs::{self, File, Permissions},
    io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::Duration,
};
use crate::task_gate::Mutex;
use std::os::unix::net::UnixStream;
#[path = "../platform/unix_dial.rs"]
mod dial;

pub type LocalStream = Arc<LocalConnection>;
pub struct LocalConnection {
    reader: Mutex<LocalInput<Socket>>,
    writer: Mutex<Arc<UnixStream>>,
    interval: RwLock<Wait>,
}
fn connection(stream: Arc<UnixStream>, interval: Wait) -> LocalStream {
    Arc::new(LocalConnection {
        reader: Mutex::new(LocalInput::new(Socket(stream.clone()))),
        writer: Mutex::new(stream),
        interval: RwLock::new(interval),
    })
}

pub async fn rv_local_connect(
    path: PathBuf,
    timeout_ms: u64,
) -> Result<Option<LocalStream>, String> {
    let interval = pipelines::rv_local_timeout(timeout_ms).await;
    connect_with(Dial { path, interval }).await
}

struct Dial {
    path: PathBuf,
    interval: Wait,
}

impl Dial {
    async fn open(&self) -> Result<Peer<LocalStream>, String> {
        match dial::open(&self.path).await {
            Ok(Some(stream)) => Ok(Peer::v_Ready(connection(stream, self.interval.clone()))),
            Ok(None) => Ok(Peer::v_Busy),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Peer::v_Missing),
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => Ok(Peer::v_Refused),
            Err(e) => Err(e.to_string()),
        }
    }
}
include!("local_frames.rs");

struct Socket(Arc<UnixStream>);

impl LocalBytes for Socket {
    async fn append(&mut self, data: &mut Vec<u8>, maximum: usize) -> io::Result<usize> {
        use std::io::Read;
        // Only expose spare bytes while the syscall runs. Cancellation
        // during the wait leaves exactly the partial frame we had read.
        crate::unix_ready::perform(&self.0, false, |mut socket| {
            let size = data.len();
            data.resize(size + maximum, 0);
            let result = socket.read(&mut data[size..]);
            data.truncate(size + result.as_ref().copied().unwrap_or(0));
            result
        }).await
    }
}

struct Packet<'a> {
    stream: &'a Arc<UnixStream>,
    data: &'a [u8],
}

impl rustv_std::RvAction<(u64,), Result<u64, String>> for Packet<'_> {
    async fn rv_invoke(&mut self, (offset,): (u64,)) -> Result<u64, String> {
        use std::io::Write;
        let part = &self.data[offset as usize..];
        crate::unix_ready::perform(self.stream, true, |mut socket| socket.write(part))
            .await
            .map(|written| written as u64)
            .map_err(|error| error.to_string())
    }
}

pub async fn rv_local_write_line(stream: LocalStream, line: String) -> Result<(), String> {
    bounded(stream.interval(), async {
        let packet = frames::rustv::rv_local_write_line(line);
        let writer = stream.writer.lock().await;
        let write = Packet { stream: &writer, data: packet.as_bytes() };
        pipelines::rv__local_output(packet.len() as u64, write).await
    }).await
}

pub async fn rv_local_forward_stdin(stream: LocalStream) -> Result<(), String> {
    use std::io::Write;
    let socket = stream.writer.lock().await.clone();
    std::thread::Builder::new()
        .name("rustv-local-stdin".into())
        .spawn(move || {
            let mut target = &*socket;
            pump_stdin(|bytes| loop {
                match target.write(bytes) {
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        crate::unix_poll::writable(&*socket)?;
                    }
                    result => return result,
                }
            });
            let _ = socket.shutdown(std::net::Shutdown::Both);
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub type LocalListener = Arc<BoundLocalSocket>;
pub struct BoundLocalSocket {
    listener: Arc<std::os::unix::net::UnixListener>,
    file: PathBuf,
    dev: u64,
    ino: u64,
}
fn same_socket(stat: &fs::Metadata, dev: u64, ino: u64) -> bool {
    stat.file_type().is_socket() && stat.dev() == dev && stat.ino() == ino
}

impl Drop for BoundLocalSocket {
    fn drop(&mut self) {
        if let Ok(stat) = fs::symlink_metadata(&self.file) {
            if same_socket(&stat, self.dev, self.ino) {
                let _ = fs::remove_file(&self.file);
            }
        }
    }
}

pub(super) fn private_directory(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let meta = fs::symlink_metadata(dir)?;
    if !meta.file_type().is_dir() {
        return Err(io::Error::other("expected private local socket directory"));
    }
    fs::set_permissions(dir, Permissions::from_mode(0o700))?;
    Ok(())
}

pub async fn rv_local_bind(file: PathBuf) -> Result<Option<LocalListener>, String> {
    let bound = worker(move || -> io::Result<_> {
        let parent = file
            .parent()
            .ok_or_else(|| io::Error::other("local socket requires a parent directory"))?;
        private_directory(parent)?;
        let lock = File::open(parent)?;
        lock.lock()?;
        let existing = match fs::symlink_metadata(&file) {
            Ok(meta) => Some(meta),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        let available = frames::rustv::rv_local_bind(
            existing.as_ref().map(|meta| meta.file_type().is_socket()),
            || match dial::probe(&file) {
                Ok(_) => Ok(true),
                Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => Ok(false),
                Err(error) => Err(error.to_string()),
            },
            || {
                // A non-cooperating process may have replaced the stale
                // socket while we probed it. Recheck under the directory lock.
                let current = fs::symlink_metadata(&file).map_err(|error| error.to_string())?;
                if !existing.as_ref().is_some_and(|old| same_socket(&current, old.dev(), old.ino())) {
                    return Err("local socket changed during bind".into());
                }
                fs::remove_file(&file).map_err(|error| error.to_string())
            },
        ).map_err(io::Error::other)?;
        if !available {
            return Ok(None);
        }
        let listener = std::os::unix::net::UnixListener::bind(&file)?;
        listener.set_nonblocking(true)?;
        fs::set_permissions(&file, Permissions::from_mode(0o600))?;
        let stat = fs::symlink_metadata(&file)?;
        Ok(Some((listener, file, stat.dev(), stat.ino())))
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(bound.map(|(listener, file, dev, ino)| {
        Arc::new(BoundLocalSocket {
            listener: Arc::new(listener),
            file,
            dev,
            ino,
        })
    }))
}

pub async fn rv_local_accept(
    listener: LocalListener,
    timeout_ms: u64,
) -> Result<Option<LocalStream>, String> {
    accept_with(timeout_ms, async {
        let stream = loop {
            match listener.listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    if timeout_ms == 0 {
                        return std::future::pending().await;
                    }
                    crate::unix_ready::wait(&listener.listener, false).await?;
                }
                Err(error) => return Err(error),
            }
        };
        stream.set_nonblocking(true)?;
        Ok(connection(Arc::new(stream), pipelines::rv_local_timeout(0).await))
    })
    .await
}
