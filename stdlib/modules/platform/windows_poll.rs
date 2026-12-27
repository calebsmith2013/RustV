// SPDX-License-Identifier: GPL-3.0-only
//! Wait for Windows sockets without reading application data.
pub(super) use std::os::windows::io::AsSocket as Descriptor;
use std::{
    io::{self, Read},
    net::{Ipv4Addr, TcpListener, TcpStream},
    os::windows::io::BorrowedSocket,
    sync::Arc,
};

pub(super) type Source = Arc<dyn Descriptor + Send + Sync>;
pub(super) type Control = TcpStream;

// Use a private, connected stream to interrupt WSAPoll. A local peer
// which connected while setting up the pair cannot become our control
// channel. The listener is closed before returning to the dispatcher.
pub(super) fn control_pair() -> io::Result<(Control, Control)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let sender = TcpStream::connect(listener.local_addr()?)?;
    let (receiver, peer) = listener.accept()?;
    if peer != sender.local_addr()? {
        return Err(io::Error::other("unexpected socket control peer"));
    }
    sender.set_nodelay(true)?;
    Ok((receiver, sender))
}

// WSAPOLLFD in winsock2.h stores SOCKET followed by two SHORT fields.
#[repr(C)]
struct Slot<'a> {
    socket: BorrowedSocket<'a>,
    events: i16,
    received: i16,
}

const POLLRDNORM: i16 = 0x0100;
const POLLWRNORM: i16 = 0x0010;

#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSAPoll(slots: *mut Slot<'_>, count: u32, timeout: i32) -> i32;
    fn WSAGetLastError() -> i32;
}

pub(super) fn ready(control: &Control, files: &[(Source, bool)]) -> io::Result<Vec<bool>> {
    let mut slots = Vec::with_capacity(files.len() + 1);
    slots.push(Slot {
        socket: control.as_socket(),
        events: POLLRDNORM,
        received: 0,
    });
    for (socket, output) in files {
        slots.push(Slot {
            socket: socket.as_socket(),
            events: if *output { POLLWRNORM } else { POLLRDNORM },
            received: 0,
        });
    }
    let count = u32::try_from(slots.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: the array is valid for count slots. BorrowedSocket and
    // the RustV snapshot keep each handle live until WSAPoll returns.
    if unsafe { WSAPoll(slots.as_mut_ptr(), count, -1) } < 0 {
        // SAFETY: read this thread's error before another Winsock call.
        return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
    }
    if slots[0].received != 0 {
        let mut wake = control;
        let _ = wake.read(&mut [0; 1024]);
    }
    Ok(slots[1..].iter().map(|slot| slot.received != 0).collect())
}
