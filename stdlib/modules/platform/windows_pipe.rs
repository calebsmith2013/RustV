// SPDX-License-Identifier: GPL-3.0-only
//! The Windows calls used by the local byte stream. All handles have
//! normal IOCP notification modes, including synchronous successes.
use super::windows_private::{self, SecurityAttributes};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
    ptr,
};

const OVERLAPPED: u32 = 0x4000_0000;
const FIRST_INSTANCE: u32 = 0x0008_0000;
const DUPLEX: u32 = 3;
const REJECT_REMOTE: u32 = 8;
const GENERIC_READ_WRITE: u32 = 0xc000_0000;
const OPEN_EXISTING: u32 = 3;
const SQOS_IDENTIFICATION: u32 = 0x0011_0000;
const CONNECTED: i32 = 535;
const PENDING: i32 = 997;
const INVALID: RawHandle = -1isize as RawHandle;

#[repr(C)]
#[derive(Default)]
struct Control {
    internal: usize,
    high: usize,
    offset: [u32; 2],
    event: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        open: u32,
        mode: u32,
        instances: u32,
        output: u32,
        input: u32,
        timeout: u32,
        security: *mut SecurityAttributes,
    ) -> RawHandle;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *mut SecurityAttributes,
        create: u32,
        flags: u32,
        template: RawHandle,
    ) -> RawHandle;
    fn CreateIoCompletionPort(
        file: RawHandle,
        port: RawHandle,
        key: usize,
        threads: u32,
    ) -> RawHandle;
    fn GetQueuedCompletionStatus(
        port: RawHandle,
        count: *mut u32,
        key: *mut usize,
        control: *mut *mut Control,
        wait: u32,
    ) -> i32;
    fn ConnectNamedPipe(file: RawHandle, control: *mut Control) -> i32;
    fn ReadFile(
        file: RawHandle,
        data: *mut u8,
        size: u32,
        count: *mut u32,
        control: *mut Control,
    ) -> i32;
    fn WriteFile(
        file: RawHandle,
        data: *const u8,
        size: u32,
        count: *mut u32,
        control: *mut Control,
    ) -> i32;
    fn CancelIoEx(file: RawHandle, control: *const Control) -> i32;
}

fn name(value: &str) -> io::Result<Vec<u16>> {
    if value.contains('\0') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(value.encode_utf16().chain([0]).collect())
}

pub(super) fn server(value: &str, first: bool) -> io::Result<OwnedHandle> {
    let path = name(value)?;
    let mode = DUPLEX | OVERLAPPED | if first { FIRST_INSTANCE } else { 0 };
    windows_private::with_attributes(|security| {
        // SAFETY: both the name and the private descriptor stay alive
        // through creation. Only a new, valid handle is transferred.
        unsafe {
            let raw = CreateNamedPipeW(
                path.as_ptr(),
                mode,
                REJECT_REMOTE,
                255,
                65536,
                65536,
                0,
                security,
            );
            if raw == INVALID {
                return Err(io::Error::last_os_error());
            }
            Ok(OwnedHandle::from_raw_handle(raw))
        }
    })
}

pub(super) fn client(value: &str) -> io::Result<OwnedHandle> {
    let path = name(value)?;
    // SAFETY: path is terminated and the optional pointer arguments
    // are null. A successful call transfers exactly one handle.
    let file = unsafe {
        let raw = CreateFileW(
            path.as_ptr(),
            GENERIC_READ_WRITE,
            0,
            ptr::null_mut(),
            OPEN_EXISTING,
            OVERLAPPED | SQOS_IDENTIFICATION,
            ptr::null_mut(),
        );
        if raw == INVALID {
            return Err(io::Error::last_os_error());
        }
        OwnedHandle::from_raw_handle(raw)
    };
    if !windows_private::owned_pipe(file.as_raw_handle())? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "local pipe belongs to another user",
        ));
    }
    Ok(file)
}

fn port() -> io::Result<OwnedHandle> {
    // SAFETY: INVALID and null request a new port with no files yet.
    unsafe {
        let raw = CreateIoCompletionPort(INVALID, ptr::null_mut(), 0, 1);
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(OwnedHandle::from_raw_handle(raw))
    }
}

fn attach(port: &OwnedHandle, file: &OwnedHandle) -> io::Result<()> {
    // SAFETY: both handles remain live. The returned port is borrowed.
    let raw = unsafe { CreateIoCompletionPort(file.as_raw_handle(), port.as_raw_handle(), 0, 0) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn next(port: &OwnedHandle) -> Option<(usize, io::Result<usize>)> {
    let (mut size, mut key, mut request) = (0, 0, ptr::null_mut());
    // SAFETY: the output slots are valid. Use the completed address
    // only as an identifier, even for a failed or cancelled transfer.
    let ok = unsafe {
        GetQueuedCompletionStatus(
            port.as_raw_handle(),
            &mut size,
            &mut key,
            &mut request,
            u32::MAX,
        )
    };
    if request.is_null() {
        return None;
    }
    let result = if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(size as usize)
    };
    Some((request as usize, result))
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Connect,
    Read,
    Write,
}

// SAFETY: the caller keeps the file and the two stable allocations
// alive and exclusively available to the OS until next dequeues this
// request. An immediate failure never queues a completion packet.
unsafe fn start(
    file: &OwnedHandle,
    kind: Kind,
    control: *mut Control,
    data: *mut u8,
    len: u32,
) -> io::Result<bool> {
    let handle = file.as_raw_handle();
    let mut ignored = 0;
    // SAFETY: the driver meets the lifetime requirements above.
    let status = unsafe {
        match kind {
            Kind::Connect => ConnectNamedPipe(handle, control),
            Kind::Read => ReadFile(handle, data, len, &mut ignored, control),
            Kind::Write => WriteFile(handle, data, len, &mut ignored, control),
        }
    };
    if status != 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(PENDING) => Ok(true),
        Some(CONNECTED) if matches!(kind, Kind::Connect) => Ok(false),
        _ => Err(error),
    }
}

fn cancel(file: &OwnedHandle, control: *const Control) {
    // SAFETY: the driver serializes cancellation with removal from its
    // registry. A null address selects the entire pipe during shutdown.
    // The request still owns both allocations until completion.
    unsafe {
        CancelIoEx(file.as_raw_handle(), control);
    }
}

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

// Keep the raw memory contract entirely on this side of the boundary.
// Pushing requires a permanent queue. No path can clear an in-flight
// entry, even if its RustV task is cancelled or the service stops.
struct Entry<T> {
    file: Arc<OwnedHandle>,
    control: Vec<Control>,
    buffer: Vec<u8>,
    ticket: Arc<T>,
}

pub(super) struct Queue<T> {
    port: OwnedHandle,
    entries: Mutex<BTreeMap<usize, Entry<T>>>,
}

impl<T> Queue<T> {
    pub(super) fn new() -> io::Result<Self> {
        Ok(Self {
            port: port()?,
            entries: Mutex::new(BTreeMap::new()),
        })
    }

    pub(super) fn attach(&self, file: &OwnedHandle) -> io::Result<()> {
        attach(&self.port, file)
    }

    pub(super) fn submit(
        &'static self,
        file: Arc<OwnedHandle>,
        kind: Kind,
        mut buffer: Vec<u8>,
        ticket: Arc<T>,
    ) -> io::Result<Option<usize>> {
        let len = buffer
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        let data = buffer.as_mut_ptr();
        let mut control = vec![Control::default()];
        let address = control.as_mut_ptr();
        let id = address as usize;
        let mut entries = self.entries.lock().unwrap();
        entries.insert(
            id,
            Entry {
                file: file.clone(),
                control,
                buffer,
                ticket,
            },
        );
        // SAFETY: each request owns a fresh control block and buffer;
        // neither allocation moves, shrinks or aliases another request.
        // Hold the lock across submission so even an immediate completion
        // cannot release them before the kernel call returns.
        match unsafe { start(&file, kind, address, data, len) } {
            Ok(true) => Ok(Some(id)),
            result => {
                entries.remove(&id);
                result.map(|_| None)
            }
        }
    }

    pub(super) fn receive(&self) -> Option<(Arc<T>, io::Result<(Vec<u8>, usize)>)> {
        let (id, result) = next(&self.port)?;
        let entry = self.entries.lock().unwrap().remove(&id)?;
        Some((entry.ticket, result.map(|n| (entry.buffer, n))))
    }

    pub(super) fn cancel(&self, id: usize, ticket: &Arc<T>) {
        let entries = self.entries.lock().unwrap();
        if let Some(entry) = entries.get(&id) {
            // A later operation could reuse this control block address.
            if Arc::ptr_eq(ticket, &entry.ticket) {
                cancel(&entry.file, entry.control.as_ptr());
            }
        }
    }
}

pub(super) fn close(file: &OwnedHandle) {
    cancel(file, ptr::null());
}
