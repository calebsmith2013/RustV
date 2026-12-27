use std::path::PathBuf;

#[derive(Clone)]
pub struct RvMount {
    pub p_id: u64,
    pub p_parent: u64,
    pub p_root: PathBuf,
    pub p_target: PathBuf,
    pub p_source: PathBuf,
    pub p_kind: String,
    pub p_major: u64,
    pub p_minor: u64,
}
#[derive(Clone)]
pub struct RvSpace {
    pub p_unit: u64,
    pub p_blocks: u64,
    pub p_free: u64,
    pub p_available: u64,
    pub p_files: u64,
    pub p_files_free: u64,
    pub p_files_available: u64,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod mount_table {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/mount_table.rs"));
}

#[cfg(target_os = "linux")]
fn parse_mount(line: Vec<u8>) -> Result<RvMount, String> {
    use std::os::unix::ffi::OsStrExt;
    let row = mount_table::rustv::rv__mount_record(line.into())?;
    let path = |name: &[u8]| PathBuf::from(std::ffi::OsStr::from_bytes(name));
    Ok(RvMount {
        p_id: row.p_id,
        p_parent: row.p_parent,
        p_major: row.p_major,
        p_minor: row.p_minor,
        p_root: path(&row.p_root),
        p_target: path(&row.p_target),
        p_kind: row.p_kind,
        p_source: path(&row.p_source),
    })
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn mount_preserves_each_native_path() {
    use std::os::unix::ffi::OsStrExt;
    let raw = b"18 3 8:2 /\xff /a\\040\xfe rw shared:5 - ext4 /\\134040\xfd rw";
    let entry = parse_mount(raw.to_vec()).unwrap();
    assert_eq!((entry.p_id, entry.p_parent, entry.p_major, entry.p_minor), (18, 3, 8, 2));
    assert_eq!(entry.p_root.as_os_str().as_bytes(), b"/\xff");
    assert_eq!(entry.p_target.as_os_str().as_bytes(), b"/a \xfe");
    assert_eq!(entry.p_source.as_os_str().as_bytes(), b"/\\040\xfd");
    assert_eq!(entry.p_kind, "ext4");
}

pub async fn rv_mounts() -> Result<RvList<RvMount>, String> {
    #[cfg(target_os = "linux")]
    {
        worker(|| {
            use std::io::BufRead;
            let f = std::fs::File::open("/proc/self/mountinfo").map_err(|e| e.to_string())?;
            let mut mounts = Vec::new();
            for line in std::io::BufReader::new(f).split(b'\n') {
                mounts.push(parse_mount(line.map_err(|e| e.to_string())?)?);
            }
            Ok(RvList::new(mounts))
        })
        .await
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("mount enumeration is unavailable on this platform".into())
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn query_space(path: &std::path::Path) -> Result<RvSpace, String> {
    #[cfg(unix)]
    let counts = {
        let (block, fragment, [blocks, free, available, files, unused, usable]) =
            rustv_sys::statvfs(path).map_err(|e| e.to_string())?;
        mount_table::rustv::rv__space_unix(
            block, fragment, blocks, free, available, files, unused, usable,
        )
    };
    #[cfg(windows)]
    let counts = {
        let (available, total, free) =
            rustv_sys::disk_free_space(path).map_err(|e| e.to_string())?;
        mount_table::rustv::rv__space_windows(available, total, free)
    };
    let (p_unit, p_blocks, p_free, p_available, p_files, p_files_free, p_files_available) = counts;
    Ok(RvSpace {
        p_unit,
        p_blocks,
        p_free,
        p_available,
        p_files,
        p_files_free,
        p_files_available,
    })
}

pub async fn rv_space(path: PathBuf) -> Result<RvSpace, String> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        worker(move || query_space(&path)).await
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = path;
        Err("filesystem statistics unavailable on this platform".into())
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn bounded_probe<T: Send + 'static>(
    ms: u64,
    query: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    static ACTIVE: AtomicUsize = AtomicUsize::new(0);
    mount_table::rustv::rv__reserve_probe(
        ms,
        || ACTIVE.load(Ordering::Acquire) as u64,
        |old, new| {
            ACTIVE
                .compare_exchange_weak(old as usize, new as usize, Ordering::AcqRel, Ordering::Acquire)
                .err()
                .map(|current| current as u64)
        },
    )?;
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            ACTIVE.fetch_sub(1, Ordering::Release);
        }
    }
    let slot = Slot;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            let answer = query();
            drop(slot);
            let _ = tx.send(answer);
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_millis(ms))
        .map_err(|e| e.to_string())?
}

pub async fn rv_space_with_timeout(path: PathBuf, ms: u64) -> Result<RvSpace, String> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        worker(move || bounded_probe(ms, move || query_space(&path))).await
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (path, ms);
        Err("filesystem statistics unavailable on this platform".into())
    }
}

pub async fn rv_args() -> RvList<PathBuf> {
    RvList::new(std::env::args_os().skip(1).map(PathBuf::from).collect())
}
pub async fn rv_stdout_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stdout().is_terminal()
}
pub async fn rv_stderr(message: String) {
    worker(move || eprintln!("{message}")).await
}
