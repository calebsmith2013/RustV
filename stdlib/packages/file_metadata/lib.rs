// SPDX-License-Identifier: GPL-3.0-only
//! Inspect one directory entry without following a final symbolic link.
use chrono::{DateTime, Datelike, TimeDelta, Utc};
use rustv_std::prelude::TaskFuture;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub p_kind: String,
    pub p_size: u64,
    pub p_modified_at: Option<String>,
    pub p_age_seconds: Option<u64>,
}

// A filesystem can report dates outside the range of RFC 3339. Check
// both conversions before formatting, including for pre-epoch timestamps.
fn utc(time: SystemTime) -> Option<String> {
    let epoch = DateTime::<Utc>::UNIX_EPOCH;
    let stamp = match time.duration_since(UNIX_EPOCH) {
        Ok(delta) => epoch.checked_add_signed(TimeDelta::from_std(delta).ok()?)?,
        Err(before) => epoch.checked_sub_signed(TimeDelta::from_std(before.duration()).ok()?)?,
    };
    (0..=9999)
        .contains(&stamp.year())
        .then(|| stamp.to_rfc3339())
}

fn times(modified: Option<SystemTime>, now: SystemTime) -> (Option<String>, Option<u64>) {
    let Some(stamp) = modified else {
        return (None, None);
    };
    let age = now
        .duration_since(stamp)
        .ok()
        .map(|elapsed| elapsed.as_secs());
    (utc(stamp), age)
}

/// Return no entry for a missing path. Other failures are errors.
/// Intermediate path components use normal OS resolution. This does not
/// open the entry for reading or guarantee that it stays unchanged.
pub fn inspect(path: PathBuf) -> TaskFuture<Result<Option<Entry>, String>> {
    Box::pin(rustv_std::worker(move || read_entry(path)))
}

fn read_entry(path: PathBuf) -> Result<Option<Entry>, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let kind = if metadata.file_type().is_symlink() {
        "symlink"
    } else if metadata.is_file() {
        "file"
    } else if metadata.is_dir() {
        "directory"
    } else {
        "other"
    };
    let (p_modified_at, p_age_seconds) = times(metadata.modified().ok(), SystemTime::now());
    Ok(Some(Entry {
        p_kind: kind.into(),
        p_size: metadata.len(),
        p_modified_at,
        p_age_seconds,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn age_truncates_after_subtraction_and_never_wraps() {
        let now = UNIX_EPOCH + Duration::from_secs(2);
        assert_eq!(times(None, now), (None, None));
        let after = now + Duration::from_secs(1);
        assert_eq!(times(Some(after), now).1, None);
        assert_eq!(times(Some(now), now).1, Some(0));
        assert_eq!(
            times(Some(UNIX_EPOCH + Duration::from_millis(1)), now).1,
            Some(1)
        );
        let before = UNIX_EPOCH - Duration::from_millis(1);
        assert_eq!(
            times(Some(before), now),
            (Some("1969-12-31T23:59:59.999+00:00".into()), Some(2))
        );
    }

    #[test]
    fn dates_beyond_the_four_digit_year_range_are_omitted() {
        if let Some(stamp) = UNIX_EPOCH.checked_add(Duration::from_secs(253402300800)) {
            assert_eq!(utc(stamp), None);
        }
    }

    #[test]
    fn invalid_path_is_an_error() {
        assert!(read_entry(PathBuf::from("invalid\0component")).is_err());
    }

    #[test]
    fn entry_type_and_size_come_from_the_link_itself() {
        let dir = std::env::temp_dir().join(format!(
            "rustv-file-metadata-{}-{}",
            std::process::id(),
            UNIX_EPOCH.elapsed().unwrap().as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("sample");
        assert_eq!(read_entry(path.clone()).unwrap(), None);
        assert_eq!(
            read_entry(dir.clone()).unwrap().unwrap().p_kind,
            "directory"
        );
        fs::write(&path, b"sample").unwrap();
        let file = read_entry(path.clone()).unwrap().unwrap();
        assert_eq!(file.p_kind, "file");
        assert_eq!(file.p_size, 6);
        #[cfg(unix)]
        {
            let link = dir.join("link");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            let row = read_entry(link.clone()).unwrap().unwrap();
            assert_eq!(row.p_kind, "symlink");
            assert_eq!(row.p_size, fs::symlink_metadata(&link).unwrap().len());
            fs::remove_file(&path).unwrap();
            assert_eq!(read_entry(link.clone()).unwrap().unwrap().p_kind, "symlink");
            fs::remove_file(link).unwrap();
        }
        #[cfg(not(unix))]
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
