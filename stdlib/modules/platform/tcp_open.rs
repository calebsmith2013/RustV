// SPDX-License-Identifier: GPL-3.0-only
//! Start one TCP connection. The RustV caller owns the wait, checks
//! SO_ERROR on readiness and decides whether to try another address.
use std::{
    io,
    net::{SocketAddr, TcpStream},
};

pub(super) struct Opening {
    pub stream: TcpStream,
    pub pending: bool,
}

// Other socket ABIs use the system connector on a worker.
#[cfg(not(any(
    windows,
    target_vendor = "apple",
    target_os = "freebsd",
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
pub(super) fn start(_: SocketAddr) -> Option<io::Result<Opening>> {
    None
}

#[cfg(any(
    windows,
    target_vendor = "apple",
    target_os = "freebsd",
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
pub(super) fn start(endpoint: SocketAddr) -> Option<io::Result<Opening>> {
    Some(native::start(endpoint))
}

#[cfg(any(
    windows,
    target_vendor = "apple",
    target_os = "freebsd",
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
    use std::ffi::{c_int, c_void};

    const INET: c_int = 2;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const INET6: c_int = 10;
    #[cfg(target_vendor = "apple")]
    const INET6: c_int = 30;
    #[cfg(target_os = "freebsd")]
    const INET6: c_int = 28;
    #[cfg(windows)]
    const INET6: c_int = 23;
    const STREAM: c_int = 1;

    #[repr(C)]
    struct Header {
        #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
        size: u8,
        #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
        family: u8,
        #[cfg(not(any(target_vendor = "apple", target_os = "freebsd")))]
        family: u16,
        port: u16,
    }

    impl Header {
        fn new<T>(family: c_int, port: u16) -> Self {
            Self {
                #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
                size: size_of::<T>() as u8,
                family: family as _,
                port: port.to_be(),
            }
        }
    }

    #[repr(C)]
    struct V4 {
        header: Header,
        address: u32,
        padding: [u8; 8],
    }

    #[repr(C)]
    struct V6 {
        header: Header,
        flow: u32,
        address: [u8; 16],
        scope: u32,
    }

    const _: () = {
        assert!(size_of::<V4>() == 16);
        assert!(size_of::<V6>() == 28);
        assert!(std::mem::offset_of!(V4, address) == 4);
        assert!(std::mem::offset_of!(V6, address) == 8);
        assert!(std::mem::offset_of!(V6, scope) == 24);
    };

    #[cfg(unix)]
    mod system {
        use super::*;
        use std::os::fd::{AsRawFd, FromRawFd};

        #[cfg(target_vendor = "apple")]
        const FLAGS: c_int = 0;
        #[cfg(target_os = "freebsd")]
        const FLAGS: c_int = 0x10000000; // SOCK_CLOEXEC
        #[cfg(any(target_os = "linux", target_os = "android"))]
        const FLAGS: c_int = 0o2000000; // SOCK_CLOEXEC

        #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
        const IN_PROGRESS: c_int = 36;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        const IN_PROGRESS: c_int = 115;

        unsafe extern "C" {
            fn socket(family: c_int, kind: c_int, protocol: c_int) -> c_int;
            fn connect(fd: c_int, address: *const c_void, length: u32) -> c_int;
            #[cfg(target_vendor = "apple")]
            fn fcntl(fd: c_int, op: c_int, ...) -> c_int;
            #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
            fn setsockopt(
                fd: c_int,
                level: c_int,
                option: c_int,
                value: *const c_void,
                length: u32,
            ) -> c_int;
        }

        pub(super) fn open(family: c_int) -> io::Result<TcpStream> {
            // SAFETY: this is a stream socket in the IPv4 or IPv6 domain.
            let fd = unsafe { socket(family, STREAM | FLAGS, 0) };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: socket returned a fresh, owned descriptor. Drop
            // closes it on every subsequent error, including cancellation.
            let stream = unsafe { TcpStream::from_raw_fd(fd) };
            #[cfg(target_vendor = "apple")]
            {
                // SAFETY: F_SETFD takes an int. Use FD_CLOEXEC on Darwin.
                if unsafe { fcntl(fd, 2, 1 as c_int) } < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
            {
                #[cfg(target_vendor = "apple")]
                const NO_SIGPIPE: c_int = 0x1022;
                #[cfg(target_os = "freebsd")]
                const NO_SIGPIPE: c_int = 0x0800;
                let on: c_int = 1;
                // SAFETY: SOL_SOCKET/SO_NOSIGPIPE copies one int.
                if unsafe {
                    setsockopt(
                        fd,
                        0xffff,
                        NO_SIGPIPE,
                        (&on as *const c_int).cast(),
                        size_of::<c_int>() as u32,
                    )
                } != 0
                {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(stream)
        }

        pub(super) fn begin(
            stream: &TcpStream,
            data: *const c_void,
            len: usize,
        ) -> io::Result<bool> {
            // SAFETY: start supplies a live sockaddr_in or sockaddr_in6
            // and its exact size. The OS copies it before returning.
            if unsafe { connect(stream.as_raw_fd(), data, len as u32) } == 0 {
                return Ok(false);
            }
            let issue = io::Error::last_os_error();
            if issue.raw_os_error() == Some(IN_PROGRESS)
                || issue.kind() == io::ErrorKind::Interrupted
            {
                Ok(true)
            } else {
                Err(issue)
            }
        }
    }

    #[cfg(windows)]
    mod system {
        use super::*;
        use std::os::windows::io::{AsRawSocket, FromRawSocket, RawSocket};

        #[link(name = "ws2_32")]
        unsafe extern "system" {
            fn WSASocketW(
                family: c_int,
                kind: c_int,
                protocol: c_int,
                info: *mut c_void,
                group: u32,
                flags: u32,
            ) -> RawSocket;
            fn connect(socket: RawSocket, address: *const c_void, length: c_int) -> c_int;
            fn WSAGetLastError() -> c_int;
        }

        fn last_error() -> io::Error {
            // SAFETY: call immediately after the failing Winsock operation.
            io::Error::from_raw_os_error(unsafe { WSAGetLastError() })
        }

        pub(super) fn open(family: c_int) -> io::Result<TcpStream> {
            // Establish the standard library's Winsock session and the
            // poll control pair even on a program's first numeric dial.
            crate::socket_ready::initialize()?;
            const OVERLAPPED: u32 = 1;
            const NO_HANDLE_INHERIT: u32 = 0x80;
            // SAFETY: no provider info or socket group is passed.
            let raw = unsafe {
                WSASocketW(
                    family,
                    STREAM,
                    0,
                    std::ptr::null_mut(),
                    0,
                    OVERLAPPED | NO_HANDLE_INHERIT,
                )
            };
            if raw == !0 {
                return Err(last_error());
            }
            // SAFETY: Winsock returned a fresh stream owned by this call.
            Ok(unsafe { TcpStream::from_raw_socket(raw) })
        }

        pub(super) fn begin(
            stream: &TcpStream,
            data: *const c_void,
            len: usize,
        ) -> io::Result<bool> {
            // SAFETY: data and length refer to the complete local address
            // value. Winsock does not retain the pointer.
            if unsafe { connect(stream.as_raw_socket(), data, len as c_int) } == 0 {
                return Ok(false);
            }
            let issue = last_error();
            if issue.kind() == io::ErrorKind::WouldBlock {
                Ok(true)
            } else {
                Err(issue)
            }
        }
    }

    pub(super) fn start(endpoint: SocketAddr) -> io::Result<Opening> {
        let stream = system::open(if endpoint.is_ipv4() { INET } else { INET6 })?;
        stream.set_nonblocking(true)?;
        let pending = match endpoint {
            SocketAddr::V4(value) => {
                let address = V4 {
                    header: Header::new::<V4>(INET, value.port()),
                    address: u32::from_ne_bytes(value.ip().octets()),
                    padding: [0; 8],
                };
                system::begin(&stream, (&address as *const V4).cast(), size_of::<V4>())?
            }
            SocketAddr::V6(value) => {
                let address = V6 {
                    header: Header::new::<V6>(INET6, value.port()),
                    flow: value.flowinfo().to_be(),
                    address: value.ip().octets(),
                    scope: value.scope_id(),
                };
                system::begin(&stream, (&address as *const V6).cast(), size_of::<V6>())?
            }
        };
        Ok(Opening { stream, pending })
    }
}
