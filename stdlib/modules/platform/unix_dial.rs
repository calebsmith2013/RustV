// SPDX-License-Identifier: GPL-3.0-only
//! Nonblocking Unix domain connects. Keep the address, constants and
//! descriptor flags checked against tests/programs/runtime/unix_process.c.
use std::{io, os::unix::net::UnixStream, path::Path, sync::Arc};

#[cfg(any(
    target_vendor = "apple",
    all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "x86",
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "riscv32"
        )
    )
))]
mod native {
    use super::*;
    use std::{
        ffi::{c_int, c_void},
        os::fd::{AsRawFd, FromRawFd},
        os::unix::ffi::OsStrExt,
    };

    #[cfg(target_vendor = "apple")]
    const WIDTH: usize = 104;
    #[cfg(not(target_vendor = "apple"))]
    const WIDTH: usize = 108;
    #[cfg(target_vendor = "apple")]
    const IN_PROGRESS: c_int = 36;
    #[cfg(not(target_vendor = "apple"))]
    const IN_PROGRESS: c_int = 115;

    const UNIX: c_int = 1;
    const STREAM: c_int = 1;

    #[repr(C)]
    struct Address {
        #[cfg(target_vendor = "apple")]
        length: u8,
        #[cfg(target_vendor = "apple")]
        family: u8,
        #[cfg(not(target_vendor = "apple"))]
        family: u16,
        path: [u8; WIDTH],
    }

    unsafe extern "C" {
        fn socket(family: c_int, kind: c_int, protocol: c_int) -> c_int;
        fn connect(fd: c_int, address: *const c_void, length: u32) -> c_int;
        #[cfg(target_vendor = "apple")]
        fn fcntl(fd: c_int, op: c_int, ...) -> c_int;
    }

    fn stream() -> io::Result<UnixStream> {
        #[cfg(not(target_vendor = "apple"))]
        const FLAGS: c_int = 0o2000000; // SOCK_CLOEXEC
        #[cfg(target_vendor = "apple")]
        const FLAGS: c_int = 0;
        // SAFETY: a stream in the local domain takes no protocol argument.
        let fd = unsafe { socket(UNIX, STREAM | FLAGS, 0) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: socket returned a new owned stream. Every later error
        // closes its descriptor through this owner.
        let owner = unsafe { UnixStream::from_raw_fd(fd) };
        #[cfg(target_vendor = "apple")]
        {
            const SET_FD: c_int = 2;
            const CLOSE_ON_EXEC: c_int = 1;
            // SAFETY: F_SETFD takes an int. The stream still owns fd.
            if unsafe { fcntl(fd, SET_FD, CLOSE_ON_EXEC) } < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        owner.set_nonblocking(true)?;
        Ok(owner)
    }

    enum Opening {
        Connected(UnixStream),
        Waiting(UnixStream),
        Busy,
    }

    fn start(path: &Path) -> io::Result<Opening> {
        // Use the standard path checks, including embedded NUL bytes.
        std::os::unix::net::SocketAddr::from_pathname(path)?;
        let bytes = path.as_os_str().as_bytes();
        if bytes.len() >= WIDTH {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let length = 2 + bytes.len() + usize::from(!bytes.is_empty());
        let mut address = Address {
            #[cfg(target_vendor = "apple")]
            length: length as u8,
            family: UNIX as _,
            path: [0; WIDTH],
        };
        address.path[..bytes.len()].copy_from_slice(bytes);
        let stream = stream()?;
        // SAFETY: the address has the platform's sockaddr_un layout, all
        // bytes are initialized, and length includes space for the NUL.
        let rc = unsafe {
            connect(
                stream.as_raw_fd(),
                std::ptr::from_ref(&address).cast(),
                length as u32,
            )
        };
        if rc == 0 {
            return Ok(Opening::Connected(stream));
        }
        let error = io::Error::last_os_error();
        match error.kind() {
            io::ErrorKind::WouldBlock => Ok(Opening::Busy),
            _ if error.raw_os_error() == Some(IN_PROGRESS) => Ok(Opening::Waiting(stream)),
            _ => Err(error),
        }
    }

    pub(crate) async fn open(path: &Path) -> io::Result<Option<Arc<UnixStream>>> {
        match start(path)? {
            Opening::Busy => Ok(None),
            Opening::Connected(stream) => Ok(Some(Arc::new(stream))),
            Opening::Waiting(stream) => {
                let stream = Arc::new(stream);
                crate::socket_ready::wait(&stream, true).await?;
                if let Some(error) = stream.take_error()? {
                    return Err(error);
                }
                Ok(Some(stream))
            }
        }
    }

    // A full queue is evidence of an active listener. A bind probe must
    // never wait for capacity while holding the directory lock.
    pub(crate) fn probe(path: &Path) -> io::Result<()> {
        start(path).map(|_| ())
    }
}

#[cfg(not(any(
    target_vendor = "apple",
    all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "x86",
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "riscv32"
        )
    )
)))]
mod native {
    use super::*;
    // Keep the platform's native address layout on other Unix ABIs.
    // Only the worker can block while establishing the connection.
    pub(crate) async fn open(path: &Path) -> io::Result<Option<Arc<UnixStream>>> {
        let address = path.to_owned();
        rustv_std::worker(move || {
            let stream = UnixStream::connect(address)?;
            stream.set_nonblocking(true)?;
            Ok(Some(Arc::new(stream)))
        }).await
    }

    pub(crate) fn probe(path: &Path) -> io::Result<()> {
        UnixStream::connect(path).map(|_| ())
    }
}

pub(super) use native::{open, probe};
