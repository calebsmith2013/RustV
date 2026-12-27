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
use tokio::{
    net::{
        unix::{OwnedReadHalf, OwnedWriteHalf},
        UnixListener, UnixStream,
    },
};

pub type LocalStream = Arc<LocalConnection>;
pub struct LocalConnection {
    reader: Mutex<LocalInput<OwnedReadHalf>>,
    writer: Mutex<OwnedWriteHalf>,
    interval: RwLock<Wait>,
}
fn connection(stream: UnixStream, interval: Wait) -> LocalStream {
    let (reader, writer) = stream.into_split();
    Arc::new(LocalConnection {
        reader: Mutex::new(LocalInput::new(reader)),
        writer: Mutex::new(writer),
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
        match UnixStream::connect(&self.path).await {
            Ok(stream) => Ok(Peer::v_Ready(connection(stream, self.interval.clone()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Peer::v_Missing),
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => Ok(Peer::v_Refused),
            Err(e) => Err(e.to_string()),
        }
    }
}
include!("local_frames.rs");

// Standard input can remain blocked after the peer closes. Use a standalone
// pump thread so a short-lived relay can exit in either direction.
pub async fn rv_local_forward_stdin(stream: LocalStream) -> Result<(), String> {
    use std::os::fd::AsFd;
    let owned = stream
        .writer
        .lock()
        .await
        .as_ref()
        .as_fd()
        .try_clone_to_owned()
        .map_err(|e| e.to_string())?;
    let socket = std::os::unix::net::UnixStream::from(owned);
    let mut target = UnixStream::from_std(socket).map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Handle::current();
    std::thread::Builder::new()
        .name("rustv-local-stdin".into())
        .spawn(move || {
            pump_stdin(|bytes| runtime.block_on(crate::net::socket_io::send(&mut target, bytes)));
            if let Ok(sock) = target.into_std() {
                let _ = sock.shutdown(std::net::Shutdown::Both);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub type LocalListener = Arc<BoundLocalSocket>;
pub struct BoundLocalSocket {
    listener: UnixListener,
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
            || match std::os::unix::net::UnixStream::connect(&file) {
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
    bound
        .map(|(listener, file, dev, ino)| {
            Ok(Arc::new(BoundLocalSocket {
                listener: UnixListener::from_std(listener).map_err(|e| e.to_string())?,
                file,
                dev,
                ino,
            }))
        })
        .transpose()
}

pub async fn rv_local_accept(
    listener: LocalListener,
    timeout_ms: u64,
) -> Result<Option<LocalStream>, String> {
    accept_with(timeout_ms, async {
        let (stream, _) = listener.listener.accept().await?;
        Ok(connection(stream, pipelines::rv_local_timeout(0).await))
    })
    .await
}
