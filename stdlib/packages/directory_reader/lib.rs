// SPDX-License-Identifier: GPL-3.0-only
//! Visit directory entries in bounded batches and inspect the file actually read.
use rustv_std::{prelude::TaskFuture, RvList};
use std::fs::{self, File, Metadata, ReadDir};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

include!(concat!(env!("RUSTV_CORE_DIR"), "/directory_batch.rs"));

#[path = "../../entry_times.rs"]
mod entry_times;

#[path = "../../read_prefix.rs"]
mod prefix;

#[derive(Clone)]
pub struct Reader(Arc<Mutex<Option<ReadDir>>>);

#[derive(Clone)]
pub struct Entry {
    pub p_path: PathBuf,
    pub p_kind: String,
    pub p_size: u64,
    pub p_age_seconds: Option<u64>,
}

#[derive(Clone)]
pub struct Batch {
    pub p_entries: RvList<Entry>,
    pub p_skipped: u64,
    pub p_finished: bool,
}

#[derive(Clone)]
pub struct Paths {
    pub p_paths: RvList<PathBuf>,
    pub p_skipped: u64,
    pub p_finished: bool,
}

#[derive(Clone)]
pub struct Sample {
    pub p_data: Arc<[u8]>,
    pub p_age_seconds: Option<u64>,
}

fn age(metadata: &Metadata) -> Option<u64> {
    let modified = entry_times::stamp(metadata.modified().ok()?);
    rustv::rv__entry_age(
        Some(modified),
        entry_times::stamp(std::time::SystemTime::now()),
    )
}

/// Open a shared, forward-only directory cursor. Clones share the same position.
pub fn open(path: PathBuf) -> TaskFuture<Result<Reader, String>> {
    Box::pin(rustv_std::worker(move || {
        open_reader(&path).map_err(|e| e.to_string())
    }))
}

/// Return none for a missing directory, preserving other open failures.
pub fn open_if_present(path: PathBuf) -> TaskFuture<Result<Option<Reader>, String>> {
    Box::pin(rustv_std::worker(move || {
        let opened = open_reader(&path).map_err(|error| rustv::rv__DirectoryIssue {
            p_missing: error.kind() == std::io::ErrorKind::NotFound,
            p_message: error.to_string(),
        });
        rustv::rv__directory_present(opened)
    }))
}

fn open_reader(path: &Path) -> std::io::Result<Reader> {
    let entries = fs::read_dir(path)?;
    Ok(Reader(Arc::new(Mutex::new(Some(entries)))))
}

/// Visit up to limit entries in native order, counting failed metadata reads.
pub fn next(reader: Reader, limit: u64) -> TaskFuture<Result<Batch, String>> {
    Box::pin(rustv_std::worker(move || read_batch(reader, limit)))
}

/// Advance the same cursor without querying metadata for each child.
pub fn next_paths(reader: Reader, limit: u64) -> TaskFuture<Result<Paths, String>> {
    Box::pin(rustv_std::worker(move || read_paths(reader, limit)))
}

fn visit<T>(
    reader: Reader,
    limit: u64,
    mut observe: impl FnMut(fs::DirEntry) -> std::io::Result<T>,
) -> Result<(Vec<T>, u64, bool), String> {
    rustv::rv__directory_limit(limit)?;
    let mut cursor = reader
        .0
        .lock()
        .map_err(|_| "directory reader unavailable")?;
    let mut entries = Vec::new();
    let progress = rustv::rv__directory_visit(limit, || {
        let entry = cursor.as_mut()?.next()?;
        match entry.and_then(&mut observe) {
            Ok(item) => {
                entries.push(item);
                Some(true)
            }
            Err(_) => Some(false),
        }
    });
    if progress.p_finished {
        *cursor = None;
    }
    Ok((entries, progress.p_skipped, progress.p_finished))
}

fn read_paths(reader: Reader, limit: u64) -> Result<Paths, String> {
    let (paths, skipped, finished) = visit(reader, limit, |entry| Ok(entry.path()))?;
    Ok(Paths {
        p_paths: RvList::new(paths),
        p_skipped: skipped,
        p_finished: finished,
    })
}

fn read_batch(reader: Reader, limit: u64) -> Result<Batch, String> {
    let (entries, skipped, finished) = visit(reader, limit, |entry| {
        let metadata = entry.metadata()?;
        let kind = rustv::rv__directory_kind(
            metadata.file_type().is_symlink(),
            metadata.is_file(),
            metadata.is_dir(),
        );
        Ok(Entry {
            p_path: entry.path(),
            p_kind: kind,
            p_size: metadata.len(),
            p_age_seconds: age(&metadata),
        })
    })?;
    Ok(Batch {
        p_entries: RvList::new(entries),
        p_skipped: skipped,
        p_finished: finished,
    })
}

/// Return bounded bytes and the age of the same open regular file.
/// Earlier path components follow normal platform path resolution.
pub fn read_regular(path: PathBuf, maximum: u64) -> TaskFuture<Result<Sample, String>> {
    Box::pin(rustv_std::worker(move || sample(&path, maximum)))
}

fn sample(path: &Path, maximum: u64) -> Result<Sample, String> {
    let initial = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    rustv::rv__directory_regular(initial.is_file(), || sample_file(path, maximum))
}

fn sample_file(path: &Path, maximum: u64) -> Result<Sample, String> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::{env::consts::{ARCH, OS}, os::unix::fs::OpenOptionsExt};
        let flags = rustv::rv__unix_sample_flags(OS.into(), ARCH.into())
            .and_then(|bits| u32::try_from(bits).ok())
            .ok_or("unsupported platform for no-follow file reads")?;
        options.custom_flags(flags as i32);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path).map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let reparse = {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    };
    #[cfg(not(windows))]
    let reparse = false;
    rustv::rv__directory_file(metadata.is_file(), metadata.len(), maximum, reparse)?;
    let bytes = checked_bytes(file, metadata.len())?;
    Ok(Sample {
        p_data: bytes.into(),
        p_age_seconds: age(&metadata),
    })
}

fn checked_bytes(mut file: impl Read, expected: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    rustv::rv__directory_sample(expected, |cap| {
        prefix::read_prefix(&mut file, cap, &mut data).map_err(|e| e.to_string())
    })?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    #[test]
    fn sample_retries_short_reads_and_checks_one_extra_byte() {
        use std::io;

        struct Split(usize);
        impl Read for Split {
            fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => Err(io::ErrorKind::Interrupted.into()),
                    2 | 3 => {
                        dst[0] = self.0 as u8;
                        Ok(1)
                    }
                    4 => {
                        assert_eq!(dst.len(), 1);
                        Ok(0)
                    }
                    _ => panic!("read past the end of a sample"),
                }
            }
        }

        let mut split = Split(0);
        assert_eq!(checked_bytes(&mut split, 2).unwrap(), [2, 3]);
        assert_eq!(split.0, 4);
    }

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir()
                .join(format!("reader-{}-{stamp}-{number}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn clones_share_a_bounded_cursor() {
        let dir = Fixture::new();
        for name in ["z", "a", "d"] {
            fs::write(dir.0.join(name), name).unwrap();
        }
        fs::create_dir(dir.0.join("sub")).unwrap();
        let mut expected: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        let cursor = open_reader(&dir.0).unwrap();
        assert!(read_batch(cursor.clone(), 0).is_err());
        assert!(read_batch(cursor.clone(), 4097).is_err());
        let mut actual = vec![];
        for _ in 0..2 {
            let batch = read_batch(cursor.clone(), 2).unwrap();
            assert_eq!(batch.p_skipped, 0);
            assert_eq!(batch.p_entries.as_slice().len(), 2);
            for entry in batch.p_entries.as_slice() {
                if entry.p_path.ends_with("sub") {
                    assert_eq!(entry.p_kind, "directory");
                } else {
                    assert_eq!(entry.p_kind, "file");
                    assert_eq!(entry.p_size, 1);
                }
                actual.push(entry.p_path.clone());
            }
        }
        // Even an unchanged directory need not return a repeatable order.
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected);
        for _ in 0..2 {
            let batch = read_batch(cursor.clone(), 4096).unwrap();
            assert!(batch.p_finished && batch.p_entries.as_slice().is_empty());
        }
    }

    #[test]
    fn path_visits_share_position_and_count_failures_against_the_limit() {
        let dir = Fixture::new();
        for name in ["a", "b", "c", "d"] {
            fs::write(dir.0.join(name), []).unwrap();
        }
        let reader = open_reader(&dir.0).unwrap();
        assert!(read_paths(reader.clone(), 0).is_err());
        let first = read_paths(reader.clone(), 1).unwrap();
        assert_eq!(first.p_paths.as_slice().len(), 1);
        let (entries, skipped, finished) = visit::<()>(reader.clone(), 2, |_| {
            Err(std::io::Error::other("fixture failure"))
        })
        .unwrap();
        assert!(entries.is_empty() && !finished);
        assert_eq!(skipped, 2);
        let last = read_batch(reader, 2).unwrap();
        assert!(last.p_finished);
        assert_eq!(last.p_entries.as_slice().len(), 1);
        assert_ne!(
            first.p_paths.as_slice()[0],
            last.p_entries.as_slice()[0].p_path
        );
    }

    #[test]
    fn concurrent_copies_visit_each_path_once() {
        let dir = Fixture::new();
        let expected: Vec<_> = (0..37)
            .map(|n| dir.0.join(format!("item-{n:02}")))
            .collect();
        for name in &expected {
            fs::write(name, []).unwrap();
        }
        let reader = open_reader(&dir.0).unwrap();
        let mut visited = Vec::new();
        let limits = [1, 2, 7, 11];
        let ready = std::sync::Barrier::new(limits.len());
        std::thread::scope(|scope| {
            let handles = limits.map(|limit| {
                let cursor = reader.clone();
                let ready = &ready;
                scope.spawn(move || {
                    let mut paths = Vec::new();
                    ready.wait();
                    loop {
                        let batch = read_batch(cursor.clone(), limit).unwrap();
                        assert_eq!(batch.p_skipped, 0);
                        assert!(batch.p_entries.as_slice().len() <= limit as usize);
                        paths.extend(batch.p_entries.as_slice().iter().map(|e| e.p_path.clone()));
                        if batch.p_finished {
                            break paths;
                        }
                    }
                })
            });
            for handle in handles {
                visited.extend(handle.join().unwrap());
            }
        });
        visited.sort();
        assert_eq!(visited, expected);
        assert!(read_batch(reader, 1).unwrap().p_finished);
    }

    #[cfg(unix)]
    #[test]
    fn paths_round_trip_without_utf8_conversion() {
        use std::os::unix::ffi::OsStrExt;
        let dir = Fixture::new();
        let path = dir.0.join(std::ffi::OsStr::from_bytes(b"raw-\xff"));
        if let Err(error) = fs::write(&path, b"hello") {
            // Some filesystems require valid Unicode names.
            let illegal_sequence = match std::env::consts::OS {
                "macos" | "ios" | "watchos" | "visionos" | "tvos" => 92,
                "freebsd" | "dragonfly" => 86,
                "netbsd" => 85,
                "solaris" | "illumos" | "nto" => 88,
                "aix" => 116,
                "hurd" => 1_073_741_930,
                "haiku" => -2_147_454_938,
                "emscripten" => 25,
                "rtems" | "vita" => 138,
                "linux" => match std::env::consts::ARCH {
                    "mips" | "mips64" | "mips32r6" | "mips64r6" => 88,
                    "sparc" | "sparc64" => 122,
                    _ => 84,
                },
                _ => 84,
            };
            assert!(
                error.kind() == std::io::ErrorKind::InvalidInput ||
                    error.raw_os_error() == Some(illegal_sequence),
                "{error}"
            );
            return;
        }
        let batch = read_batch(open_reader(&dir.0).unwrap(), 2).unwrap();
        assert!(batch.p_finished);
        assert_eq!(batch.p_skipped, 0);
        let [entry] = batch.p_entries.as_slice() else {
            panic!("expected exactly one file");
        };
        assert_eq!(entry.p_path, path);
        assert_eq!(&*sample(&entry.p_path, 5).unwrap().p_data, b"hello");
    }

    #[test]
    fn file_limit_and_modification_age() {
        let dir = Fixture::new();
        let path = dir.0.join("data");
        assert!(open_reader(&path).is_err());
        assert!(sample(&path, 0).is_err());
        assert!(sample(&dir.0, u64::MAX).is_err());
        fs::write(&path, []).unwrap();
        assert!(sample(&path, 0).unwrap().p_data.is_empty());
        fs::write(&path, [0xff, 0x00]).unwrap();
        assert!(sample(&path, 1).is_err());
        let file = File::options().write(true).open(&path).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(946684800))
            .unwrap();
        let row = sample(&path, 2).unwrap();
        assert_eq!(&*row.p_data, &[0xff, 0x00]);
        assert!(row.p_age_seconds.unwrap() > 86400);
        file.set_modified(SystemTime::now() + Duration::from_secs(86400))
            .unwrap();
        assert_eq!(sample(&path, 2).unwrap().p_age_seconds, None);
    }

    #[test]
    fn changed_length_is_rejected_without_reading_past_the_probe() {
        let mut source = b"abcde".as_slice();
        assert!(checked_bytes(&mut source, 2).is_err());
        assert_eq!(source, b"de");
        assert!(checked_bytes(source, 3).is_err());
        assert!(checked_bytes(source, u64::MAX).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn link_is_listed_but_never_sampled() {
        let dir = Fixture::new();
        let link = dir.0.join("alias");
        fs::write(dir.0.join("data"), "x").unwrap();
        std::os::unix::fs::symlink("data", &link).unwrap();
        assert!(sample(&link, 1).is_err());
        let batch = read_batch(open_reader(&dir.0).unwrap(), 3).unwrap();
        assert!(batch.p_finished);
        assert!(batch
            .p_entries
            .as_slice()
            .iter()
            .any(|e| e.p_path == link && e.p_kind == "symlink"));
    }
}
