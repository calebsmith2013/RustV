// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]
//! Assemble in-memory ZIP files on the SDK worker pool.

use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{
    collections::HashSet,
    io::{Cursor, Write},
    sync::Arc,
};
use zip::{write::SimpleFileOptions, CompressionMethod, DateTime, ZipWriter};

#[derive(Clone)]
pub struct Entry {
    name: String,
    data: Arc<[u8]>,
}

/// Describe a member. No filesystem access is involved.
pub fn entry(name: String, data: Arc<[u8]>) -> Entry {
    Entry { name, data }
}

fn valid_name(name: &str) -> bool {
    !name.contains(['\\', ':'])
        && !name.chars().any(char::is_control)
        && name.len() <= u16::MAX as usize
        && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn encode(entries: RvList<Entry>, limit: u64) -> Result<Arc<[u8]>, String> {
    // Each member needs at least one local header and one directory record.
    // Reject impossible budgets before cloning names or starting compression.
    if (entries.len() as u64).saturating_mul(76).saturating_add(22) > limit {
        return Err("ZIP directory exceeds byte limit".into());
    }
    let mut remaining = limit;
    let mut names = HashSet::new();
    for file in entries.elements() {
        if !valid_name(&file.name) {
            return Err("expected a relative ZIP file name with forward slashes".into());
        }
        remaining = remaining
            .checked_sub(file.name.len() as u64)
            .and_then(|n| n.checked_sub(file.data.len() as u64))
            .ok_or("ZIP input exceeds byte limit")?;
        if !names.insert(file.name) {
            return Err("duplicate ZIP file name".into());
        }
    }
    drop(names);

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        // These are new buffers. Use one file mode and creator on every host.
        .system(zip::System::Unix)
        .unix_permissions(0o644)
        .last_modified_time(DateTime::default());
    for file in entries.elements() {
        writer
            .start_file(
                file.name,
                options.large_file(file.data.len() as u64 >= u32::MAX as u64),
            )
            .map_err(|e| e.to_string())?;
        writer.write_all(&file.data).map_err(|e| e.to_string())?;
    }
    let bytes = writer.finish().map_err(|e| e.to_string())?.into_inner();
    if bytes.len() as u64 > limit {
        return Err("ZIP output exceeds byte limit".into());
    }
    Ok(Arc::from(bytes))
}

/// Bound the total name and payload bytes, and separately the returned archive.
pub fn create(entries: RvList<Entry>, limit: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || encode(entries, limit)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use zip::ZipArchive;

    fn member(name: &str, data: &[u8]) -> Entry {
        entry(name.to_owned(), Arc::from(data))
    }

    #[test]
    fn deflated_bytes_have_stable_order_and_timestamp() {
        let files = RvList::new(vec![
            member("nested/雪.bin", &[0, 255, 0]),
            member("empty", b""),
        ]);
        let bytes = encode(files.clone(), 1024).unwrap();
        assert_eq!(encode(files.clone(), bytes.len() as u64).unwrap(), bytes);
        assert!(encode(files, bytes.len() as u64 - 1).is_err());
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert_eq!(
            archive.file_names().collect::<Result<Vec<_>, _>>().unwrap(),
            ["nested/雪.bin", "empty"]
        );
        let mut first = archive.by_index(0).unwrap();
        assert_eq!(first.compression(), CompressionMethod::Deflated);
        assert_eq!(first.last_modified(), Some(DateTime::default()));
        let mut read = Vec::new();
        first.read_to_end(&mut read).unwrap();
        assert_eq!(read, [0, 255, 0]);
    }

    #[test]
    fn empty_and_compressible_inputs_obey_both_limits() {
        let empty = encode(RvList::new(vec![]), 22).unwrap();
        assert_eq!(empty.len(), 22);
        assert!(encode(RvList::new(vec![]), 21).is_err());
        let files = RvList::new(vec![member("x", &[0; 2048])]);
        assert!(encode(files.clone(), 2048).is_err());
        assert!(encode(files, 2049).unwrap().len() < 2048);
    }

    #[test]
    fn rejects_bad_paths_and_repeated_names() {
        for name in [
            "", "a/", "/a", "a//b", ".", "../a", "a/./b", "a/b/..", "a\\b", "C:x", "a\0b",
        ] {
            assert!(
                encode(RvList::new(vec![member(name, b"")]), 1024).is_err(),
                "{name:?}"
            );
        }
        assert!(encode(
            RvList::new(vec![member("a", b"1"), member("a", b"2")]),
            1024
        )
        .is_err());
        assert!(!valid_name(&"x".repeat(65536)));
    }
}
