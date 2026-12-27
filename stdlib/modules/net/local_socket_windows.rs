//! Per-user duplex named pipes, addressed by the caller's logical socket path.
use crate::encoding::Sha256;
use std::{io, os::windows::{ffi::OsStrExt, io::AsRawHandle}, path::{Path,PathBuf}, pin::Pin,
    sync::{Arc,RwLock}, time::Duration};
use crate::task_gate::Mutex;
use tokio::{io::{AsyncRead, AsyncWrite},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions}};

pub type LocalStream = Arc<LocalConnection>;
pub struct LocalConnection {
    reader: Mutex<LocalInput<Pin<Box<dyn AsyncRead + Send>>>>,
    writer: Mutex<Pin<Box<dyn AsyncWrite + Send>>>,
    interval: RwLock<Wait>,
}
fn connection<T: AsyncRead + AsyncWrite + Unpin + Send + 'static>(pipe:T, interval:Wait) -> LocalStream {
    let (read,write)=crate::net::socket_io::split(pipe);
    Arc::new(LocalConnection { reader:Mutex::new(LocalInput::new(Box::pin(read))),writer:Mutex::new(Box::pin(write)),interval:RwLock::new(interval) })
}
include!("local_frames.rs");
fn pipe_name(path:&Path)->io::Result<String> {
    let mut key=Sha256::new();
    key.update(super::windows_private::user_sid()?.as_bytes());
    for unit in std::path::absolute(path)?.as_os_str().encode_wide() {
        key.update(unit.to_le_bytes());
    }
    Ok(format!(r"\\.\pipe\RustV-{}",key.finish()))
}

fn create(name:&str, first:bool)->io::Result<NamedPipeServer> {
    super::windows_private::with_attributes(|attributes| {
        // Tokio creates the kernel pipe synchronously, before the descriptor goes out of scope.
        unsafe { ServerOptions::new().first_pipe_instance(first).reject_remote_clients(true)
            .create_with_security_attributes_raw(name, std::ptr::from_mut(attributes).cast()) }
    })
}
pub type LocalListener=Arc<BoundLocalPipe>;
pub struct BoundLocalPipe { name:String, server:Mutex<NamedPipeServer> }

pub async fn rv_local_bind(path:PathBuf)->Result<Option<LocalListener>,String> {
    let name=pipe_name(&path).map_err(|e|e.to_string())?;
    match create(&name,true) {
        Ok(server)=>Ok(Some(Arc::new(BoundLocalPipe {name,server:Mutex::new(server)}))),
        Err(e) if e.kind()==io::ErrorKind::PermissionDenied => {
            // A namespace collision is reusable only if the kernel object belongs to this user.
            let active = rv_local_connect(path, 500).await?.is_some();
            frames::rustv::rv_local_bind(Some(true), || Ok(active), || Err(e.to_string()))?;
            Ok(None)
        }
        Err(e)=>Err(e.to_string()),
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
        next.connect().await?;
        let replacement = create(&listener.name, false)?;
        Ok(connection(std::mem::replace(&mut *next, replacement), interval))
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
        match ClientOptions::new().open(&self.name) {
            Ok(pipe) => {
                if !super::windows_private::owned_pipe(pipe.as_raw_handle()).map_err(|e| e.to_string())? {
                    return Err("local pipe belongs to another user".into());
                }
                Ok(Peer::v_Ready(connection(pipe, self.interval.clone())))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Peer::v_Missing),
            Err(e) if e.raw_os_error() == Some(231) => Ok(Peer::v_Busy),
            Err(e) => Err(e.to_string()),
        }
    }
}

pub async fn rv_local_forward_stdin(stream:LocalStream)->Result<(),String> {
    let runtime=tokio::runtime::Handle::current();
    std::thread::Builder::new().name("rustv-local-stdin".into()).spawn(move || {
        // Keep the writer locked until the complete block has been sent.
        // Release it before reading stdin again or shutting the pipe down.
        let mut guard = None;
        pump_stdin(|bytes| {
            let pipe = guard.get_or_insert_with(|| runtime.block_on(stream.writer.lock()));
            let n = runtime.block_on(crate::net::socket_io::send(&mut **pipe, bytes))?;
            if n == bytes.len() {
                guard = None;
            }
            Ok(n)
        });
        drop(guard);
        // Named pipes have no socket-style half-close. Cancel the pending read on stdin EOF.
        let _ = runtime.block_on(async {
            crate::net::socket_io::shutdown(&mut *stream.writer.lock().await).await
        });
    }).map_err(|e|e.to_string())?;
    Ok(())
}
