// SPDX-License-Identifier: GPL-3.0-only
//! Linux descriptor ownership and blocking I/O for core/fs/inotify.rv.
use super::{Change, Events};
#[path = "inotify.rs"]
mod inotify;
use std::{
    collections::BTreeMap,
    net::Shutdown,
    fs::File,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
};

include!(concat!(env!("RUSTV_CORE_DIR"), "/inotify.rs"));

fn open() -> Result<File, String> {
    inotify::open().map_err(|e| e.to_string())
}

struct Listener {
    stop: UnixStream,
    source: host::Source,
    handle: thread::JoinHandle<()>,
}

impl Listener {
    fn stop(self) {
        self.source.stopping.store(true, Ordering::Release);
        let _ = self.stop.shutdown(Shutdown::Both);
        let _ = self.handle.join();
    }
}

pub(super) struct State {
    initial: Option<File>,
    paths: BTreeMap<PathBuf, bool>,
    reader: Option<Listener>,
    events: Arc<Events>,
}

impl State {
    pub(super) fn new(events: Arc<Events>) -> Result<Self, String> {
        Ok(Self {
            initial: Some(open()?),
            paths: BTreeMap::new(),
            reader: None,
            events,
        })
    }

    pub(super) fn install(&mut self, paths: BTreeMap<PathBuf, bool>) -> Result<bool, String> {
        if paths.is_empty() {
            if let Some(reader) = self.reader.take() {
                reader.stop();
            }
            self.paths.clear();
            return Ok(false);
        }
        if let Some(reader) = &self.reader {
            if self.paths == paths
                && !reader.source.stale.load(Ordering::Acquire)
                && !reader.handle.is_finished()
            {
                return Ok(true);
            }
        }

        // Prepare a complete replacement before switching readers. A missing
        // root or a descriptor limit leaves the previous subscription intact.
        let fd = match self.initial.take() {
            Some(fd) => fd,
            None => open()?,
        };
        let (stop, wake) = UnixStream::pair().map_err(|e| e.to_string())?;
        let source = Arc::new(host::Input {
            fd,
            wake,
            events: self.events.clone(),
            stale: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
        });
        let nodes = rustv::rv_register(source.clone(), paths.clone().into())?;
        let input = source.clone();
        let handle = thread::Builder::new()
            .name("rustv-watch".into())
            .spawn(move || {
                if let Err(reason) = rustv::rv_listen(input.clone(), nodes) {
                    if !input.stopping.load(Ordering::Acquire) {
                        input.stale.store(true, Ordering::Release);
                        input.events.push(Change::rescan(reason));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        if let Some(old) = self.reader.replace(Listener {
            stop,
            source,
            handle,
        }) {
            old.stop();
        }
        self.paths = paths;
        Ok(true)
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(reader) = self.reader.take() {
            reader.stop();
        }
    }
}

mod host {
    use super::rustv::{rv_Event, RvList};
    use super::*;
    use std::{ffi::OsStr, fs, io::{self, Read}, os::unix::ffi::OsStrExt};

    pub(crate) type Source = Arc<Input>;

    pub(crate) struct Input {
        pub(super) fd: File,
        pub(super) wake: UnixStream,
        pub(super) events: Arc<Events>,
        pub(super) stale: AtomicBool,
        pub(super) stopping: AtomicBool,
    }

    pub(super) fn rv_attach(
        source: Source,
        name: PathBuf,
        root: bool,
    ) -> Result<Option<(u64, bool)>, String> {
        if source.stopping.load(Ordering::Acquire) {
            return Err("watch closed".into());
        }
        let mask = rustv::rv__inotify_mask(root) as u32;
        match inotify::attach(&source.fd, &name, mask) {
            Ok(id) => Ok(Some((id, !root || name.is_dir()))),
            Err(error) => {
                let code = error.raw_os_error().unwrap_or_default();
                if rustv::rv__inotify_skip(root, std::env::consts::ARCH.into(), code as u64) {
                    return Ok(None);
                }
                Err(format!("{}: {error}", name.display()))
            }
        }
    }

    pub(super) fn rv_detach(source: Source, id: u64) {
        inotify::detach(&source.fd, id);
    }

    pub(super) fn rv_folders(name: PathBuf) -> Result<RvList<PathBuf>, String> {
        let mut children = Vec::new();
        let stream = match fs::read_dir(&name) {
            Ok(stream) => stream,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(RvList::new(children));
            }
            Err(e) => return Err(format!("{}: {e}", name.display())),
        };
        for item in stream {
            let item = item.map_err(|e| e.to_string())?;
            match item.file_type() {
                Ok(kind) if kind.is_dir() => children.push(item.path()),
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", item.path().display())),
            }
        }
        Ok(RvList::new(children))
    }

    pub(super) fn rv_under(name: PathBuf, base: PathBuf) -> bool {
        name.starts_with(base)
    }

    pub(super) fn rv_joined(mut base: PathBuf, name: PathBuf) -> PathBuf {
        if !name.as_os_str().is_empty() {
            base.push(name);
        }
        base
    }

    pub(super) fn rv_deliver(
        source: Source,
        kind: String,
        names: RvList<PathBuf>,
        message: String,
    ) {
        if kind == "rescan" {
            source.stale.store(true, Ordering::Release);
        }
        source.events.push(Change {
            p_kind: kind,
            p_paths: rustv_std::RvList::from_shared(names.into_shared()),
            p_message: message,
        });
    }

    // Poll the cancellation socket alongside inotify. A single bounded
    // kernel read per turn keeps shutdown responsive during event floods.
    pub(super) fn rv_receive(source: Source) -> Result<Option<RvList<rv_Event>>, String> {
        rustv::rv__inotify_receive(
            || {
                match crate::unix_poll::watch(&source.wake, &source.fd) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
                    Err(e) => Err(e.to_string()),
                    Ok((stop, ready)) => Ok(Some((
                        stop || source.stopping.load(Ordering::Acquire),
                        ready,
                    ))),
                }
            },
            || {
                let mut bytes = [0u8; 32 * 1024];
                let data = match (&source.fd).read(&mut bytes) {
                    Ok(n) => &bytes[..n],
                    Err(e) if matches!(e.kind(), io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock) => {
                        return Ok(None);
                    }
                    Err(e) => return Err(e.to_string()),
                };
                rustv::rv__inotify_batch(
                    data.len() as u64,
                    cfg!(target_endian = "little"),
                    |i| u64::from(data[i as usize]),
                    |start, end| PathBuf::from(OsStr::from_bytes(&data[start as usize..end as usize])),
                ).map(Some)
            },
        )
    }
}
