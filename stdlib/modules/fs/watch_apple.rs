// SPDX-License-Identifier: GPL-3.0-only
//! FSEvents owns the native event source and dispatches onto a serial queue.
use super::{Change, Events};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{c_char, c_void, CStr, CString, OsStr},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

include!(concat!(env!("RUSTV_CORE_DIR"), "/fsevents.rs"));

mod host {
    use super::PathBuf;
    pub(super) fn rv_parent(mut path: PathBuf) -> Option<PathBuf> {
        path.pop().then_some(path)
    }
}

type Ref = *const c_void;
type Handle = *mut c_void;
#[repr(C)]
struct Context {
    version: isize,
    info: Handle,
    retain: unsafe extern "C" fn(Ref) -> Ref,
    release: unsafe extern "C" fn(Ref),
    description: Option<unsafe extern "C" fn(Ref) -> Ref>,
}
type Callback =
    unsafe extern "C" fn(Ref, Handle, usize, *const *const c_char, *const u32, *const u64);

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFTypeArrayCallBacks: c_void;
    fn CFArrayCreateMutable(allocator: Ref, capacity: isize, callbacks: Ref) -> Handle;
    fn CFArrayAppendValue(array: Handle, value: Ref);
    fn CFStringCreateWithFileSystemRepresentation(allocator: Ref, name: *const c_char) -> Ref;
    fn CFRelease(object: Ref);
}

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn FSEventStreamCreate(
        allocator: Ref,
        callback: Callback,
        context: *const Context,
        paths: Ref,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> Handle;
    fn FSEventStreamSetDispatchQueue(stream: Handle, queue: Handle);
    fn FSEventStreamStart(stream: Handle) -> u8;
    fn FSEventStreamStop(stream: Handle);
    fn FSEventStreamInvalidate(stream: Handle);
    fn FSEventStreamRelease(stream: Handle);
}

#[link(name = "System")]
extern "C" {
    fn dispatch_queue_create(label: *const c_char, attributes: Ref) -> Handle;
    fn dispatch_release(queue: Handle);
}

struct Delivery {
    roots: rustv::RvMap<PathBuf, bool>,
    events: Arc<Events>,
    active: AtomicBool,
    stale: AtomicBool,
}

unsafe extern "C" fn retain(info: Ref) -> Ref {
    // SAFETY: info identifies the Arc passed to FSEventStreamCreate.
    unsafe {
        Arc::increment_strong_count(info.cast::<Delivery>());
    }
    info
}

unsafe extern "C" fn release(info: Ref) {
    // SAFETY: balances the matching retain by the framework.
    unsafe {
        Arc::decrement_strong_count(info.cast::<Delivery>());
    }
}

unsafe extern "C" fn receive(
    _stream: Ref,
    info: Handle,
    count: usize,
    names: *const *const c_char,
    flags: *const u32,
    _ids: *const u64,
) {
    // SAFETY: FSEvents retains the context for the lifetime of this call.
    let delivery = unsafe { &*info.cast::<Delivery>() };
    let result = std::panic::catch_unwind(|| {
        rustv::rv__deliver_changes(
            delivery.roots.clone(),
            count as u64,
            || delivery.active.load(Ordering::Acquire),
            |index| {
                let i = usize::try_from(index).expect("file event index");
                assert!(i < count);
                // SAFETY: without UseCFTypes, names contains count NUL-terminated
                // filesystem paths. The corresponding flags have the same length.
                let (raw, bits) = unsafe { (CStr::from_ptr(*names.add(i)), *flags.add(i)) };
                (PathBuf::from(OsStr::from_bytes(raw.to_bytes())), u64::from(bits))
            },
            |stale, kind, paths, message| {
                if stale {
                    delivery.stale.store(true, Ordering::Release);
                }
                delivery.events.push(Change {
                    p_kind: kind,
                    p_paths: rustv_std::RvList::from_shared(paths.into_shared()),
                    p_message: message,
                });
            },
        );
    });
    if result.is_err() {
        delivery.stale.store(true, Ordering::Release);
    }
}

struct Paths(Handle);
impl Paths {
    fn new(names: BTreeSet<PathBuf>) -> Result<Self, String> {
        // SAFETY: the standard CF callbacks retain each string in the array.
        let array =
            unsafe { CFArrayCreateMutable(ptr::null(), 0, ptr::addr_of!(kCFTypeArrayCallBacks)) };
        if array.is_null() {
            return Err("could not allocate directory paths".into());
        }
        let paths = Self(array);
        for name in names {
            let bytes = CString::new(name.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
            // SAFETY: bytes lives through string creation. On success, the
            // array takes its own reference before we release the original.
            unsafe {
                let string =
                    CFStringCreateWithFileSystemRepresentation(ptr::null(), bytes.as_ptr());
                if string.is_null() {
                    return Err(format!("cannot watch {}", name.display()));
                }
                CFArrayAppendValue(paths.0, string);
                CFRelease(string);
            }
        }
        Ok(paths)
    }
}
impl Drop for Paths {
    fn drop(&mut self) {
        // SAFETY: new acquired this non-null array exactly once.
        unsafe {
            CFRelease(self.0);
        }
    }
}

struct Stream {
    stream: Handle,
    queue: Handle,
    delivery: Arc<Delivery>,
}

// SAFETY: only the mutex-protected owner manipulates these handles.
// Dispatch receives the retained Delivery, never a pointer to Stream.
unsafe impl Send for Stream {}

impl Stream {
    fn start(paths: &BTreeMap<PathBuf, bool>, events: Arc<Events>) -> Result<Self, String> {
        let mut roots = BTreeMap::new();
        let mut directories = BTreeSet::new();
        for (name, tree) in paths {
            let path = name
                .canonicalize()
                .map_err(|e| format!("{}: {e}", name.display()))?;
            let directory = path.is_dir();
            let base = if directory {
                path.as_path()
            } else {
                path.parent().ok_or("missing watch directory")?
            };
            directories.insert(base.to_owned());
            *roots.entry(path).or_insert(false) |= directory && *tree;
        }
        let names = Paths::new(directories)?;
        let delivery = Arc::new(Delivery {
            roots: roots.into(),
            events,
            active: AtomicBool::new(true),
            stale: AtomicBool::new(false),
        });
        let info = Arc::into_raw(delivery.clone());
        let context = Context {
            version: 0,
            info: info.cast_mut().cast(),
            retain,
            release,
            description: None,
        };
        const NO_DEFER: u32 = 0x02;
        const WATCH_ROOT: u32 = 0x04;
        const FILE_EVENTS: u32 = 0x10;
        // SAFETY: the stream copies the context and retains its own reference
        // to Delivery. Release our temporary reference even if creation failed.
        let stream = unsafe {
            let stream = FSEventStreamCreate(
                ptr::null(),
                receive,
                &context,
                names.0,
                u64::MAX,
                0.03,
                FILE_EVENTS | NO_DEFER | WATCH_ROOT,
            );
            drop(Arc::from_raw(info));
            stream
        };
        if stream.is_null() {
            return Err("could not create file event stream".into());
        }
        // SAFETY: the queue label has static storage. Null attributes request
        // serial delivery. Only a scheduled stream needs invalidation.
        let queue = unsafe {
            let queue = dispatch_queue_create(c"rustv.fs.watch".as_ptr(), ptr::null());
            if queue.is_null() {
                FSEventStreamRelease(stream);
                return Err("could not create file event queue".into());
            }
            FSEventStreamSetDispatchQueue(stream, queue);
            if FSEventStreamStart(stream) == 0 {
                FSEventStreamInvalidate(stream);
                FSEventStreamRelease(stream);
                dispatch_release(queue);
                return Err("could not start file event stream".into());
            }
            queue
        };
        Ok(Self {
            stream,
            queue,
            delivery,
        })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.delivery.active.store(false, Ordering::Release);
        // SAFETY: start returned a scheduled, running stream and an owned
        // dispatch queue. Stop delivery before releasing either reference.
        unsafe {
            FSEventStreamStop(self.stream);
            FSEventStreamInvalidate(self.stream);
            FSEventStreamRelease(self.stream);
            dispatch_release(self.queue);
        }
    }
}

pub(super) struct State {
    paths: BTreeMap<PathBuf, bool>,
    stream: Option<Stream>,
    events: Arc<Events>,
}
impl State {
    pub(super) fn new(events: Arc<Events>) -> Result<Self, String> {
        Ok(Self {
            paths: BTreeMap::new(),
            stream: None,
            events,
        })
    }

    pub(super) fn install(&mut self, paths: BTreeMap<PathBuf, bool>) -> Result<bool, String> {
        if paths.is_empty() {
            self.stream = None;
            self.paths.clear();
            return Ok(false);
        }
        if self.paths == paths
            && self
                .stream
                .as_ref()
                .is_some_and(|s| !s.delivery.stale.load(Ordering::Acquire))
        {
            return Ok(true);
        }
        self.stream = Some(Stream::start(&paths, self.events.clone())?);
        self.paths = paths;
        Ok(true)
    }
}
