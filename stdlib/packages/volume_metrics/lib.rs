// SPDX-License-Identifier: GPL-3.0-only
//! Find local volume roots without probing capacity or walking directories.
//! Call space_with_timeout separately for the roots a program needs.

use rustv_std::{prelude::TaskFuture, RvList};
use std::path::PathBuf;

include!(concat!(env!("RUSTV_CORE_DIR"), "/volume_roots.rs"));

#[cfg(any(test, target_os = "linux"))]
fn candidates(rows: Vec<rustv::rv__VolumeRoot>, macos: bool) -> Result<Listing, String> {
    rustv::rv__volume_candidates(rustv::RvList::new(rows), macos).map(listing)
}

#[cfg(any(test, target_os = "linux", target_os = "macos"))]
fn listing((kept, filtered): (rustv::RvList<rustv::rv__VolumeRoot>, bool)) -> Listing {
    let volumes = kept.into_vec().into_iter().map(|row| Volume {
        p_root: row.p_target,
        p_filesystem: row.p_kind,
    });
    Listing::new(volumes.collect(), filtered)
}

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(target_os = "macos", all(test, unix)))]
mod macos;
#[cfg(any(windows, test))]
mod windows;

#[derive(Clone)]
pub struct Volume {
    pub p_root: PathBuf,
    pub p_filesystem: Option<String>,
}

#[derive(Clone)]
pub struct Listing {
    pub p_volumes: RvList<Volume>,
    pub p_filtered: bool,
}

impl Listing {
    fn new(volumes: Vec<Volume>, filtered: bool) -> Self {
        Self {
            p_volumes: RvList::new(volumes),
            p_filtered: filtered,
        }
    }
}

/// Enumerate local candidates. A filtered list cannot establish that a
/// previously observed mount disappeared from the system.
pub fn local() -> TaskFuture<Result<Listing, String>> {
    #[cfg(target_os = "linux")]
    return Box::pin(async {
        let mounts = rustv_std::rv_mounts().await?;
        linux::select(mounts.into_vec())
    });
    #[cfg(target_os = "macos")]
    return Box::pin(rustv_std::worker(macos::list));
    #[cfg(windows)]
    return Box::pin(rustv_std::worker(windows::list));
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    Box::pin(async { Err("local volumes are unavailable on this platform".into()) })
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
mod tests {
    use super::*;

    #[test]
    fn native_roots_are_absolute_and_distinct() {
        let listing = rustv_std::block_on(local()).unwrap();
        let mut roots = std::collections::HashSet::new();
        for row in listing.p_volumes.as_slice() {
            assert!(row.p_root.is_absolute());
            assert!(roots.insert(&row.p_root));
            assert!(row.p_filesystem.as_ref().is_none_or(|s| !s.is_empty()));
        }
        assert!(!roots.is_empty() || listing.p_filtered);
        #[cfg(target_os = "macos")]
        assert!(roots.iter().any(|root| root.as_os_str() == "/"));
    }
}
