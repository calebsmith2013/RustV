//! Per-user duplex named pipes, addressed by the caller's logical socket path.
use sha2::{Sha256, Digest};
use std::{io, os::windows::{ffi::OsStrExt, io::AsRawHandle}, path::{Path,PathBuf}, pin::Pin,
    sync::{Arc,atomic::{AtomicU64, Ordering}}, time::Duration};
use tokio::{io::{AsyncRead, AsyncWrite, AsyncWriteExt, AsyncBufReadExt, BufReader}, sync::Mutex,
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions}};

pub type LocalStream = Arc<LocalConnection>;
pub struct LocalConnection {
    reader: Mutex<BufReader<Pin<Box<dyn AsyncRead + Send>>>>,
    writer: Mutex<Pin<Box<dyn AsyncWrite + Send>>>,
    timeout_ms: AtomicU64,
}
fn connection<T: AsyncRead + AsyncWrite + Send + 'static>(pipe:T, timeout_ms:u64) -> LocalStream {
    let (read,write)=tokio::io::split(pipe);
    Arc::new(LocalConnection { reader:Mutex::new(BufReader::new(Box::pin(read))),writer:Mutex::new(Box::pin(write)),timeout_ms:AtomicU64::new(timeout_ms) })
}
include!("local_frames.rs");
fn pipe_name(path:&Path)->io::Result<String> {
    let mut key=Sha256::new();
    key.update(super::windows_private::user_sid()?.as_bytes());
    for unit in std::path::absolute(path)?.as_os_str().encode_wide() {
        key.update(unit.to_le_bytes());
    }
    Ok(format!(r"\\.\pipe\RustV-{:x}",key.finalize()))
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
            if rv_local_connect(path,500).await?.is_some() { Ok(None) } else { Err(e.to_string()) }
        }
        Err(e)=>Err(e.to_string()),
    }
}
pub async fn rv_local_accept(listener:LocalListener,ms:u64)->Result<Option<LocalStream>,String> {
    let mut next=listener.server.lock().await;
    match tokio::time::timeout(Duration::from_millis(ms), next.connect()).await {
        Err(_)=>Ok(None),
        Ok(Err(e))=>Err(e.to_string()),
        Ok(Ok(()))=>{
            let replacement=create(&listener.name,false).map_err(|e|e.to_string())?;
            Ok(Some(connection(std::mem::replace(&mut *next,replacement),0)))
        }
    }
}
pub async fn rv_local_connect(path:PathBuf,ms:u64)->Result<Option<LocalStream>,String> {
    let name=pipe_name(&path).map_err(|e|e.to_string())?;
    bounded(ms,async {
        loop {
            match ClientOptions::new().open(&name) {
                Ok(pipe)=>{
                    if !super::windows_private::owned_pipe(pipe.as_raw_handle())? {
                        return Err(io::Error::new(io::ErrorKind::PermissionDenied,"local pipe belongs to another user"));
                    }
                    return Ok(Some(connection(pipe,ms)));
                }
                Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(None),
                Err(e) if e.raw_os_error()==Some(231)=>tokio::time::sleep(Duration::from_millis(10)).await,
                Err(e)=>return Err(e),
            }
        }
    }).await
}
pub async fn rv_local_forward_stdin(stream:LocalStream)->Result<(),String> {
    let runtime=tokio::runtime::Handle::current();
    std::thread::Builder::new().name("rustv-local-stdin".into()).spawn(move || {
        use io::Read;
        let mut stdin=io::stdin().lock();
        let mut buf=[0;8192];
        loop {
            let count=match stdin.read(&mut buf) {
                Ok(0)=>break,Ok(n)=>n,Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,Err(_)=>break,
            };
            if runtime.block_on(async {stream.writer.lock().await.write_all(&buf[..count]).await}).is_err(){break;}
        }
        // Named pipes have no socket-style half-close. Cancel the pending read on stdin EOF.
        let _=runtime.block_on(async {stream.writer.lock().await.shutdown().await});
    }).map_err(|e|e.to_string())?;
    Ok(())
}
