// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::worker;
use std::{
    fs::{self, File, Permissions},
    io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{
        unix::{OwnedReadHalf, OwnedWriteHalf},
        UnixListener, UnixStream,
    },
    sync::Mutex,
};

pub type LocalStream = Arc<LocalConnection>;
pub struct LocalConnection {
    reader: Mutex<BufReader<OwnedReadHalf>>,
    writer: Mutex<OwnedWriteHalf>,
    timeout_ms: AtomicU64,
}
fn connection(stream: UnixStream, timeout_ms: u64) -> LocalStream {
    let (reader, writer) = stream.into_split();
    Arc::new(LocalConnection {
        reader: Mutex::new(BufReader::new(reader)),
        writer: Mutex::new(writer),
        timeout_ms: AtomicU64::new(timeout_ms),
    })
}

async fn bounded<T>(
    ms: u64,
    operation: impl std::future::Future<Output = io::Result<T>>,
) -> Result<T, String> {
    if ms == 0 {
        return operation.await.map_err(|error| error.to_string());
    }
    tokio::time::timeout(Duration::from_millis(ms), operation)
        .await
        .map_err(|_| "local socket operation timed out".to_string())?
        .map_err(|error| error.to_string())
}

pub async fn rv_local_connect(
    path: PathBuf,
    timeout_ms: u64,
) -> Result<Option<LocalStream>, String> {
    let result = async {
        match UnixStream::connect(path).await {
            Ok(stream) => Ok(Some(connection(stream, timeout_ms))),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    };
    bounded(timeout_ms, result).await
}
pub async fn rv_local_timeout(stream: LocalStream, timeout_ms: u64) {
    stream.timeout_ms.store(timeout_ms, Ordering::Relaxed);
}

pub async fn rv_local_write_line(stream: LocalStream, line: String) -> Result<(), String> {
    bounded(stream.timeout_ms.load(Ordering::Relaxed), async {
        let mut writer = stream.writer.lock().await;
        writer.write_all(line.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await
    })
    .await
}

pub async fn rv_local_read_line(
    stream: LocalStream,
    max_bytes: u64,
) -> Result<Option<String>, String> {
    bounded(stream.timeout_ms.load(Ordering::Relaxed), async {
        let mut reader = stream.reader.lock().await;
        let mut data = Vec::new();
        loop {
            let available = reader.fill_buf().await?;
            if available.is_empty() {
                if data.is_empty() {
                    return Ok(None);
                }
                break;
            }
            let newline = available.iter().position(|byte| *byte == b'\n');
            let count = newline.unwrap_or(available.len());
            if (data.len() as u64).saturating_add(count as u64) > max_bytes {
                return Err(io::Error::other("local socket frame exceeds size limit"));
            }
            data.extend_from_slice(&available[..count]);
            reader.consume(count + usize::from(newline.is_some()));
            if newline.is_some() {
                break;
            }
        }
        if data.last() == Some(&b'\r') {
            data.pop();
        }
        String::from_utf8(data)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    })
    .await
}

pub async fn rv_local_exchange_line(stream: LocalStream, line: String) -> Result<String, String> {
    rv_local_write_line(stream.clone(), line).await?;
    rv_local_read_line(stream, 65536)
        .await?
        .ok_or_else(|| "connection closed before returning a line".to_string())
}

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
    let target = UnixStream::from_std(socket).map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Handle::current();
    std::thread::Builder::new()
        .name("rustv-local-stdin".into())
        .spawn(move || {
            use std::io::Read;
            let mut input = io::stdin().lock();
            let mut buffer = [0; 8192];
            loop {
                let read = match input.read(&mut buffer) {
                    Ok(size) if size != 0 => size,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    _ => break,
                };
                if runtime
                    .block_on(async {
                        let mut bytes = &buffer[..read];
                        while !bytes.is_empty() {
                            target.writable().await?;
                            match target.try_write(bytes) {
                                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                                Ok(n) => bytes = &bytes[n..],
                                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                                Err(e) => return Err(e),
                            }
                        }
                        Ok(())
                    })
                    .is_err()
                {
                    break;
                }
            }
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
impl Drop for BoundLocalSocket {
    fn drop(&mut self) {
        if let Ok(stat) = fs::symlink_metadata(&self.file) {
            if stat.dev() == self.dev && stat.ino() == self.ino {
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
        if let Ok(metadata) = fs::symlink_metadata(&file) {
            if !metadata.file_type().is_socket() {
                return Err(io::Error::other("existing path is not a Unix socket"));
            }
            match std::os::unix::net::UnixStream::connect(&file) {
                Ok(_) => return Ok(None),
                Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => fs::remove_file(&file)?,
                Err(e) => return Err(e),
            }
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
    let accepted = tokio::time::timeout(
        Duration::from_millis(timeout_ms),
        listener.listener.accept(),
    )
    .await;
    match accepted {
        Ok(Ok((stream, _))) => Ok(Some(connection(stream, 0))),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Ok(None),
    }
}
