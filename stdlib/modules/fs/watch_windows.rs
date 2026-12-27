// SPDX-License-Identifier: GPL-3.0-only
//! A single completion port serves all the roots of one Windows watcher.
use super::{Change, Events};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};

// See tests/programs/runtime/watch_layout.c for native layout and flags.
type Handle = *mut std::ffi::c_void;
const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;
const CSTR_EQUAL: i32 = 2;
const FILE_LIST_DIRECTORY: u32 = 1;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const FILE_SHARE_DELETE: u32 = 4;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
// File and directory names, attributes, size, last write, creation and security.
const CHANGES: u32 = 0x15f;

#[repr(C)]
#[derive(Default)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: [u32; 2],
    event: usize,
}

type CompletionRoutine = unsafe extern "system" fn(u32, u32, *mut Overlapped);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CompareStringOrdinal(
        left: *const u16,
        left_size: i32,
        right: *const u16,
        right_size: i32,
        ignore_case: i32,
    ) -> i32;
    fn CreateIoCompletionPort(file: Handle, port: Handle, key: usize, workers: u32) -> Handle;
    fn GetQueuedCompletionStatus(
        port: Handle,
        count: *mut u32,
        key: *mut usize,
        operation: *mut *mut Overlapped,
        milliseconds: u32,
    ) -> i32;
    fn PostQueuedCompletionStatus(
        port: Handle,
        count: u32,
        key: usize,
        operation: *const Overlapped,
    ) -> i32;
    fn ReadDirectoryChangesW(
        directory: Handle,
        data: Handle,
        capacity: u32,
        subtree: i32,
        mask: u32,
        returned: *mut u32,
        operation: *mut Overlapped,
        callback: Option<CompletionRoutine>,
    ) -> i32;
    fn CancelIoEx(file: Handle, operation: *const Overlapped) -> i32;
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/watch_windows.rs"));

struct Control {
    handle: OwnedHandle,
    closed: AtomicBool,
}
type Port = Arc<Control>;

fn create_port() -> io::Result<Port> {
    // SAFETY: INVALID_HANDLE_VALUE requests a new, unassociated port.
    let port = unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, ptr::null_mut(), 0, 1) };
    if port.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the successful call returned a new handle owned by this port.
    Ok(Arc::new(Control {
        handle: unsafe { OwnedHandle::from_raw_handle(port) },
        closed: AtomicBool::new(false),
    }))
}

struct Directory {
    file: File,
    base: PathBuf,
    filter: Option<Vec<u16>>,
    recursive: bool,
    previous: Option<rustv::RvList<u16>>,
}

impl Directory {
    fn open(path: &Path, tree: bool) -> io::Result<Self> {
        let directory = fs::metadata(path)?.is_dir();
        let (base, filter) = if directory {
            (path, None)
        } else {
            let name = path
                .file_name()
                .ok_or_else(|| io::Error::other("missing file name"))?;
            (
                path.parent().unwrap_or(Path::new("")),
                Some(name.encode_wide().collect()),
            )
        };
        let folder = if base.as_os_str().is_empty() {
            Path::new(".")
        } else {
            base
        };
        let file = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED)
            .open(folder)?;
        Ok(Self {
            file,
            base: base.into(),
            filter,
            recursive: tree && directory,
            previous: None,
        })
    }

    fn matches(&self, name: &[u16]) -> bool {
        let Some(filter) = &self.filter else {
            return true;
        };
        // SAFETY: these counted UTF-16 strings are bounded by the Windows path
        // limit and the notification buffer. Neither needs a terminating NUL.
        unsafe {
            CompareStringOrdinal(
                filter.as_ptr(),
                filter.len() as i32,
                name.as_ptr(),
                name.len() as i32,
                1,
            ) == CSTR_EQUAL
        }
    }

    fn deliver(&mut self, data: Arc<[u8]>, events: &Events) -> Result<(), String> {
        let previous = self.previous.take();
        self.previous = rustv::rv__deliver_notices(
            data,
            previous,
            |units| self.matches(units.as_slice()),
            |units| self.base.join(OsString::from_wide(units.as_slice())),
            |kind, paths, message| {
                events.push(Change {
                    p_kind: kind,
                    p_paths: rustv_std::RvList::from_shared(paths.into_shared()),
                    p_message: message,
                });
            },
        )?;
        Ok(())
    }
}

// The first field identifies the allocation in a completion packet.
// OVERLAPPED has a DWORD-aligned size, as required for the byte buffer.
#[repr(C)]
struct Read {
    operation: Overlapped,
    bytes: [u8; 32 * 1024],
}

struct Requests {
    port: Port,
    directories: Vec<Directory>,
    pending: usize,
}

impl Requests {
    fn start(&mut self, index: usize, mut read: Box<Read>) -> io::Result<()> {
        let folder = &self.directories[index];
        read.operation = Overlapped::default();
        let size = read.bytes.len() as u32;
        let data = Box::into_raw(read);
        // SAFETY: one operation per file. Transfer the stable allocation to the
        // port until its packet arrives, including after cancellation.
        let queued = unsafe {
            ReadDirectoryChangesW(
                folder.file.as_raw_handle(),
                ptr::addr_of_mut!((*data).bytes).cast(),
                size,
                folder.recursive.into(),
                CHANGES,
                ptr::null_mut(),
                data.cast(),
                None,
            )
        };
        if queued == 0 {
            let error = io::Error::last_os_error();
            // SAFETY: the operation failed before being queued.
            unsafe {
                drop(Box::from_raw(data));
            }
            return Err(error);
        }
        self.pending += 1;
        Ok(())
    }

    fn open(port: Port, paths: &BTreeMap<PathBuf, bool>) -> Result<Self, String> {
        let mut requests = Self {
            port,
            directories: Vec::new(),
            pending: 0,
        };
        for (path, tree) in paths {
            let folder =
                Directory::open(path, *tree).map_err(|e| format!("{}: {e}", path.display()))?;
            let index = requests.directories.len();
            // SAFETY: both handles remain owned by requests. Each association
            // uses the stable index of its directory.
            if unsafe {
                CreateIoCompletionPort(
                    folder.file.as_raw_handle(),
                    requests.port.handle.as_raw_handle(),
                    index,
                    0,
                )
            }
            .is_null()
            {
                return Err(io::Error::last_os_error().to_string());
            }
            requests.directories.push(folder);
            requests
                .start(
                    index,
                    Box::new(Read {
                        operation: Overlapped::default(),
                        bytes: [0; 32 * 1024],
                    }),
                )
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(requests)
    }

    fn receive(&mut self) -> io::Result<Option<(usize, Box<Read>, io::Result<usize>)>> {
        let mut count = 0;
        let mut index = 0;
        let mut operation = ptr::null_mut();
        // SAFETY: the port stays open and this thread is its only consumer.
        let ok = unsafe {
            GetQueuedCompletionStatus(
                self.port.handle.as_raw_handle(),
                &mut count,
                &mut index,
                &mut operation,
                // A finite wait also bounds shutdown if posting a wakeup fails.
                2000,
            )
        };
        if operation.is_null() {
            let error = io::Error::last_os_error();
            let code = error.raw_os_error().unwrap_or_default() as u32;
            if !rustv::rv__notice_wake(ok != 0, code.into()) {
                return Err(error);
            }
            return Ok(None);
        }
        let result = if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(count as usize)
        };
        // SAFETY: only start queues non-null packets. A success or failure
        // packet returns ownership of exactly one allocation to this thread.
        let read = unsafe { Box::from_raw(operation.cast::<Read>()) };
        self.pending -= 1;
        Ok(Some((index, read, result)))
    }

    fn listen(&mut self, events: &Events) -> Result<(), String> {
        while !self.port.closed.load(Ordering::Acquire) {
            let Some((index, read, result)) = self.receive().map_err(|e| e.to_string())? else {
                continue;
            };
            let (count, failure) = match result {
                Ok(count) => (count, None),
                Err(error) => {
                    let code = error.raw_os_error().unwrap_or_default() as u32;
                    (0, Some((u64::from(code), error.to_string())))
                }
            };
            let n = rustv::rv__notice_size(read.bytes.len() as u64, count as u64, failure)?;
            let data: Arc<[u8]> = Arc::from(&read.bytes[..n as usize]);
            self.start(index, read).map_err(|e| e.to_string())?;
            self.directories[index].deliver(data, events)?;
        }
        Ok(())
    }
}

impl Drop for Requests {
    fn drop(&mut self) {
        for folder in &self.directories {
            // SAFETY: these file handles are dedicated to this thread.
            unsafe {
                CancelIoEx(folder.file.as_raw_handle(), ptr::null());
            }
        }
        // Cancellation is asynchronous. Wait for every queued allocation,
        // including on partial setup, before closing directory handles.
        while self.pending != 0 {
            if self.receive().is_err() {
                break;
            }
        }
    }
}

struct Listener {
    port: Port,
    handle: Option<thread::JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.port.closed.store(true, Ordering::Release);
        // SAFETY: a null packet requests shutdown on this private port.
        unsafe {
            PostQueuedCompletionStatus(self.port.handle.as_raw_handle(), 0, 0, ptr::null());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub(super) struct State {
    initial: Option<Port>,
    listener: Option<Listener>,
    paths: Arc<BTreeMap<PathBuf, bool>>,
    events: Arc<Events>,
}

impl State {
    pub(super) fn new(events: Arc<Events>) -> Result<Self, String> {
        Ok(Self {
            initial: Some(create_port().map_err(|e| e.to_string())?),
            listener: None,
            paths: Arc::default(),
            events,
        })
    }

    pub(super) fn install(&mut self, paths: BTreeMap<PathBuf, bool>) -> Result<bool, String> {
        if paths.is_empty() {
            self.listener = None;
            self.paths = Arc::default();
            return Ok(false);
        }
        if *self.paths == paths
            && self
                .listener
                .as_ref()
                .filter(|l| !l.port.closed.load(Ordering::Acquire))
                .and_then(|l| l.handle.as_ref())
                .is_some_and(|h| !h.is_finished())
        {
            return Ok(true);
        }
        let port = match self.initial.take() {
            Some(port) => port,
            None => create_port().map_err(|e| e.to_string())?,
        };
        let worker = port.clone();
        let paths = Arc::new(paths);
        let roots = paths.clone();
        let events = self.events.clone();
        let (signal, ready) = mpsc::sync_channel(0);
        let handle = thread::Builder::new()
            .name("rustv-watch".into())
            .spawn(move || match Requests::open(worker, &roots) {
                Err(error) => {
                    let _ = signal.send(Err(error));
                }
                Ok(mut requests) => {
                    if signal.send(Ok(())).is_ok() {
                        if let Err(message) = requests.listen(&events) {
                            if !requests.port.closed.swap(true, Ordering::AcqRel) {
                                events.push(Change::rescan(message));
                            }
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let reader = Listener {
            port,
            handle: Some(handle),
        };
        ready.recv().map_err(|e| e.to_string())??;
        self.listener = Some(reader);
        self.paths = paths;
        Ok(true)
    }
}
