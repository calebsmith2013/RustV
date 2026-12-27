// SPDX-License-Identifier: GPL-3.0-only
//! Per-user duplex named pipes, addressed by the caller's logical socket path.
use crate::{
    encoding::Sha256,
    pipe_jobs::{Operation, Pipe},
    task_gate::Mutex,
};
use std::{
    io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::Duration,
};

pub type LocalStream = Arc<LocalConnection>;
pub struct LocalConnection {
    reader: Mutex<LocalInput<Input>>,
    writer: Mutex<Arc<Pipe>>,
    interval: RwLock<Wait>,
}

fn connection(pipe: Arc<Pipe>, interval: Wait) -> LocalStream {
    let input = Input {
        pipe: pipe.clone(),
        read: None,
    };
    Arc::new(LocalConnection {
        reader: Mutex::new(LocalInput::new(input)),
        writer: Mutex::new(pipe),
        interval: RwLock::new(interval),
    })
}

include!("local_frames.rs");

struct Input {
    pipe: Arc<Pipe>,
    read: Option<Operation>,
}

impl Input {
    async fn page(&mut self, maximum: usize) -> io::Result<(Vec<u8>, usize)> {
        // Keep the read with the connection. A timeout may race with
        // completion, including one that has already consumed bytes.
        if self.read.is_none() {
            self.read = Some(self.pipe.read(maximum)?);
        }
        let result = self.read.as_mut().unwrap().wait().await;
        self.read = None;
        result
    }
}

impl LocalBytes for Input {
    async fn append(&mut self, data: &mut Vec<u8>, maximum: usize) -> io::Result<usize> {
        match self.page(maximum).await {
            Ok((page, n)) => {
                data.extend_from_slice(&page[..n]);
                Ok(n)
            }
            Err(e)
                if e.kind() == io::ErrorKind::BrokenPipe
                    || matches!(e.raw_os_error(), Some(109 | 232 | 233 | 995)) =>
            {
                Ok(0)
            }
            Err(e) => Err(e),
        }
    }
}

struct Packet<'a> {
    stream: &'a Pipe,
    data: &'a [u8],
}

impl rustv_std::RvAction<(u64,), Result<u64, String>> for Packet<'_> {
    async fn rv_invoke(&mut self, (offset,): (u64,)) -> Result<u64, String> {
        self.stream
            .write(&self.data[offset as usize..])
            .await
            .map(|n| n as u64)
            .map_err(|error| error.to_string())
    }
}

fn pipe_name(path: &Path) -> io::Result<String> {
    let mut key = Sha256::new();
    key.update(super::windows_private::user_sid()?.as_bytes());
    for unit in std::path::absolute(path)?.as_os_str().encode_wide() {
        key.update(unit.to_le_bytes());
    }
    Ok(format!(r"\\.\pipe\RustV-{}", key.finish()))
}

enum Accept {
    Waiting(Operation),
    Ready,
    Failed,
}

struct Server {
    pipe: Arc<Pipe>,
    state: Accept,
}

fn create(name: &str, first: bool) -> io::Result<Server> {
    let pipe = Pipe::server(name, first)?;
    let state = Accept::Waiting(pipe.connect()?);
    Ok(Server { pipe, state })
}

pub type LocalListener = Arc<BoundLocalPipe>;
pub struct BoundLocalPipe {
    name: String,
    server: Mutex<Server>,
}

pub async fn rv_local_bind(path: PathBuf) -> Result<Option<LocalListener>, String> {
    let name = pipe_name(&path).map_err(|e| e.to_string())?;
    match create(&name, true) {
        Ok(server) => Ok(Some(Arc::new(BoundLocalPipe {
            name,
            server: Mutex::new(server),
        }))),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            // A namespace collision is reusable only if the kernel object belongs to this user.
            let active = rv_local_connect(path, 500).await?.is_some();
            frames::rustv::rv_local_bind(Some(true), || Ok(active), || Err(e.to_string()))?;
            Ok(None)
        }
        Err(e) => Err(e.to_string()),
    }
}
pub async fn rv_local_accept(
    listener: LocalListener,
    ms: u64,
) -> Result<Option<LocalStream>, String> {
    accept_with(ms, async {
        // Contending accepts share the pending pipe. A caller's own
        // deadline includes the time spent waiting for exclusive access.
        let interval = pipelines::rv_local_timeout(0).await;
        let mut next = listener.server.lock().await;
        // Keep a connected client if allocating the next server fails.
        // A failed connect can only be replaced, never handed to a caller.
        if matches!(next.state, Accept::Failed) {
            *next = create(&listener.name, false)?;
        }
        if let Accept::Waiting(connect) = &mut next.state {
            if let Err(error) = connect.wait().await {
                next.state = Accept::Failed;
                return Err(error);
            }
            next.state = Accept::Ready;
        }
        let replacement = create(&listener.name, false)?;
        Ok(connection(
            std::mem::replace(&mut *next, replacement).pipe,
            interval,
        ))
    })
    .await
}

pub async fn rv_local_connect(path: PathBuf, ms: u64) -> Result<Option<LocalStream>, String> {
    let name = pipe_name(&path).map_err(|e| e.to_string())?;
    let interval = pipelines::rv_local_timeout(ms).await;
    connect_with(Dial { name, interval }).await
}

struct Dial {
    name: String,
    interval: Wait,
}

impl Dial {
    async fn open(&self) -> Result<Peer<LocalStream>, String> {
        match Pipe::client(&self.name) {
            Ok(pipe) => Ok(Peer::v_Ready(connection(pipe, self.interval.clone()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Peer::v_Missing),
            Err(e) if e.raw_os_error() == Some(231) => Ok(Peer::v_Busy),
            Err(e) => Err(e.to_string()),
        }
    }
}

pub async fn rv_local_forward_stdin(stream: LocalStream) -> Result<(), String> {
    use rustv_std::block_on;
    std::thread::Builder::new()
        .name("rustv-local-stdin".into())
        .spawn(move || {
            let mut guard = None;
            pump_stdin(|bytes| {
                let pipe = guard.get_or_insert_with(|| block_on(stream.writer.lock()));
                let n = block_on(pipe.write(bytes))?;
                if n == bytes.len() {
                    guard = None;
                }
                Ok(n)
            });
            drop(guard);
            block_on(stream.writer.lock()).close();
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
