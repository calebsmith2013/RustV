// SPDX-License-Identifier: GPL-3.0-only
//! Private build directories shared by the compiler commands.
use std::{
    fs,
    io::{self, ErrorKind, Read},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

// Compare staged content without allocating a pair of file-sized buffers.
// Reuse one allocation across all the files in an imported library.
#[derive(Default)]
pub(crate) struct FileComparison(Vec<u8>);

impl FileComparison {
    pub(crate) fn equal(&mut self, mut expected: impl Read, mut current: impl Read) -> io::Result<bool> {
        const BLOCK: usize = 64 * 1024;
        self.0.resize(2 * BLOCK, 0);
        let (left, right) = self.0.split_at_mut(BLOCK);
        loop {
            let size = match expected.read(left) {
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                other => other?,
            };
            if size == 0 {
                return match current.read(&mut right[..1]) {
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    other => Ok(other? == 0),
                };
            }
            match current.read_exact(&mut right[..size]) {
                Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(false),
                other => other?,
            }
            if left[..size] != right[..size] {
                return Ok(false);
            }
        }
    }
}

#[cfg(rv_scanner)]
use super::super::scanner::rv_driver_stage as stage_name;

// Keep stage zero usable without the RustV driver.
#[cfg(not(rv_scanner))]
fn stage_name(
    key: Option<u64>,
    unique: impl Fn() -> String,
    mut create: impl FnMut(String) -> Result<bool, String>,
) -> Result<String, String> {
    if let Some(key) = key {
        let name = format!(".rustv-build-{key:016x}");
        if create(name.clone())? { return Ok(name); }
    }
    let prefix = unique();
    for n in 0..64 {
        let name = format!(".rustv-{prefix}-{n}");
        if create(name.clone())? { return Ok(name); }
    }
    Err("cannot choose a temporary build directory".into())
}

// A unique directory also contains the compiler's temporary outputs. Never
// reuse another process's directory or place a binary beside a user's sources.
pub(crate) struct Work(pub(crate) PathBuf);

impl Work {
    pub(crate) fn new(parent: &Path) -> Result<Self, String> {
        Self::stage(parent, None)
    }

    // rustc tracks the entire output path in its incremental dependency
    // graph. Prefer a repeatable directory when caching, but only if this
    // invocation created it. A busy or stale name forces a private fallback.
    pub(crate) fn stage(parent: &Path, key: Option<&Path>) -> Result<Self, String> {
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        let key = key.map(|key| {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            key.hash(&mut hasher);
            hasher.finish()
        });
        let unique = || {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            format!("{}-{stamp}", std::process::id())
        };
        let name = stage_name(key, unique, |name| {
            let dir = parent.join(name);
            match builder.create(&dir) {
                Ok(()) => Ok(true),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
                Err(e) => Err(format!("cannot create {}: {e}", dir.display())),
            }
        })?;
        Ok(Self(parent.join(name)))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        if let Err(error) = remove(&self.0) {
            if error.kind() != ErrorKind::NotFound {
                use io::Write;
                let _ = writeln!(
                    io::stderr().lock(),
                    "warning: cannot clear temporary build directory {}: {error}",
                    self.0.display()
                );
            }
        }
    }
}

#[cfg(not(windows))]
fn remove(path: &Path) -> io::Result<()> {
    fs::remove_dir_all(path)
}

#[cfg(all(windows, rv_scanner))]
use super::super::scanner::rv_driver_cleanup_delay as cleanup_delay;

#[cfg(all(windows, not(rv_scanner)))]
fn cleanup_delay(code: u64, elapsed: u64, attempt: u64) -> u64 {
    if elapsed >= 2000 || !matches!(code, 5 | 32 | 33 | 145 | 303) { return 0; }
    8 << attempt.min(4)
}

#[cfg(windows)]
fn remove(path: &Path) -> io::Result<()> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::time::{Duration, Instant};

    const DIRECTORY: u32 = 0x10;
    const REPARSE_POINT: u32 = 0x400;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const SHARE_READ_WRITE: u32 = 3;

    // Pin the directory while retrying. Another compiler must never be
    // able to reuse a cached build path between two recursive removals.
    let guard = fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_WRITE)
        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
        .open(path)?;
    if guard.metadata()?.file_attributes() & REPARSE_POINT != 0 {
        return Err(io::Error::other("build directory replaced by a link"));
    }

    let clear = || -> io::Result<()> {
        for entry in fs::read_dir(path)? {
            let item = entry?;
            let flags = item.metadata()?.file_attributes();
            if flags & DIRECTORY == 0 {
                fs::remove_file(item.path())?;
            } else if flags & REPARSE_POINT != 0 {
                fs::remove_dir(item.path())?;
            } else {
                fs::remove_dir_all(item.path())?;
            }
        }
        Ok(())
    };
    let start = Instant::now();
    let mut attempt = 0;
    while let Err(error) = clear() {
        let code = error.raw_os_error().unwrap_or_default() as u64;
        let delay = cleanup_delay(code, start.elapsed().as_millis() as u64, attempt);
        if delay == 0 { return Err(error); }
        std::thread::sleep(Duration::from_millis(delay));
        attempt += 1;
    }
    drop(guard);
    fs::remove_dir(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn finish_cleanup_after_transient_sharing_violation() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::Duration;
        let root = std::env::temp_dir();
        let key = root.join(format!("bundle-{}", std::process::id()));
        let work = Work::stage(&root, Some(&key)).unwrap();
        let folder = work.0.clone();
        let payload = folder.join("payload");
        fs::create_dir(&payload).unwrap();
        let path = payload.join("worker.exe");
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        assert!(fs::remove_file(&path).is_err());
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(780));
            drop(file);
        });
        drop(work);
        release.join().unwrap();
        let reusable = !folder.try_exists().unwrap();
        if !reusable {
            let _ = fs::remove_dir_all(&folder);
        }
        assert!(
            reusable,
            "temporary files left after work finished: {folder:?}"
        );
        let fresh = Work::stage(&root, Some(&key)).unwrap();
        assert_eq!(fresh.0, folder);
    }

    #[test]
    fn stable_name_and_busy_fallback() {
        let root = Work::new(&std::env::temp_dir()).unwrap();
        let key = Path::new("build with spaces");
        let first = Work::stage(&root.0, Some(key)).unwrap();
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut expected = DefaultHasher::new();
        key.hash(&mut expected);
        let pinned = root.0.join(format!(".rustv-build-{:016x}", expected.finish()));
        assert_eq!(first.0, pinned);
        let other = Work::stage(&root.0, Some(key)).unwrap();
        assert!(other.0.file_name().unwrap().to_str().unwrap()
            .starts_with(&format!(".rustv-{}-", std::process::id())));
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            for path in [&first.0, &other.0] {
                assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
            }
        }
        drop(first);
        assert_eq!(Work::stage(&root.0, Some(key)).unwrap().0, pinned);
        let blocked = root.0.join("blocked");
        fs::write(&blocked, b"keep").unwrap();
        assert!(Work::stage(&blocked, Some(key)).err().unwrap().starts_with("cannot create "));
        assert_eq!(fs::read(&blocked).unwrap(), b"keep");
    }

    #[test]
    fn leave_busy_cache_names_and_link_targets_alone() {
        let root = Work::new(&std::env::temp_dir()).unwrap();
        let key = root.0.join("cache");
        let busy = Work::stage(&root.0, Some(&key)).unwrap();
        let keep = busy.0.join("kept");
        fs::write(&keep, b"keep").unwrap();
        let other = Work::stage(&root.0, Some(&key)).unwrap();
        let path = other.0.clone();
        assert_ne!(busy.0, path);
        let nested = path.join("nested");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("generated"), b"temporary").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&busy.0, nested.join("outside")).unwrap();
        #[cfg(windows)]
        {
            // Creating a directory link can require developer mode.
            if let Err(error) = std::os::windows::fs::symlink_dir(&busy.0, path.join("outside")) {
                assert_eq!(error.raw_os_error(), Some(1314), "{error}");
            }
        }
        drop(other);
        assert!(!path.try_exists().unwrap());
        assert_eq!(fs::read(keep).unwrap(), b"keep");
    }

    #[test]
    fn compare_staged_content() {
        let mut compare = FileComparison::default();
        let data = vec![0x31; 2 * 65536 + 1];
        assert!(compare.equal(&[][..], &[][..]).unwrap());
        assert!(compare.equal(&data[..], &data[..]).unwrap());
        for size in [0, 1, 65535, 65536, 65537, data.len() - 1] {
            assert!(!compare.equal(&data[..size], &data[..]).unwrap());
            assert!(!compare.equal(&data[..], &data[..size]).unwrap());
            let mut changed = data.clone();
            changed[size] ^= 1;
            assert!(!compare.equal(&data[..], &changed[..]).unwrap());
        }
        assert!(compare.equal(&data[..65536], &data[..65536]).unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn persistent_lock_is_reported() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = Work::new(&std::env::temp_dir()).unwrap();
        let path = root.0.join("busy");
        fs::create_dir(&path).unwrap();
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(path.join("locked.exe"))
            .unwrap();
        assert!(remove(&path).is_err());
        drop(file);
        remove(&path).unwrap();
        assert!(!path.try_exists().unwrap());
    }
}
