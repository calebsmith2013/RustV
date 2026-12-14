// SPDX-License-Identifier: GPL-3.0-only
use super::{Listing, Volume};
use rustv_std::RvMount;
use std::collections::HashSet;

pub(super) fn select(mounts: Vec<RvMount>) -> Listing {
    // A stacked mount may hide a different filesystem at the same path.
    // Do not choose a layer based on mountinfo order.
    let mut seen = HashSet::new();
    let mut ambiguous = HashSet::new();
    for row in &mounts {
        if !seen.insert(&row.p_target) {
            ambiguous.insert(row.p_target.clone());
        }
    }

    let mut volumes = Vec::new();
    let mut filtered = false;
    for row in mounts {
        // Do not guess locality from a source name. In particular, skip
        // network, automounter and arbitrary FUSE filesystems.
        let supported = matches!(
            row.p_kind.as_str(),
            "ext2"
                | "ext3"
                | "ext4"
                | "xfs"
                | "btrfs"
                | "f2fs"
                | "vfat"
                | "exfat"
                | "ntfs"
                | "ntfs3"
                | "zfs"
                | "jfs"
                | "reiserfs"
                | "hfs"
                | "hfsplus"
                | "tmpfs"
                | "devtmpfs"
                | "overlay"
        );
        if !supported || !row.p_target.is_absolute() || ambiguous.contains(&row.p_target) {
            filtered = true;
            continue;
        }
        volumes.push(Volume {
            p_root: row.p_target,
            p_filesystem: Some(row.p_kind),
        });
    }
    Listing::new(volumes, filtered)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, kind: &str) -> RvMount {
        RvMount {
            p_id: 1,
            p_parent: 0,
            p_root: "/".into(),
            p_target: path.into(),
            p_source: "/dev/example".into(),
            p_kind: kind.into(),
            p_major: 1,
            p_minor: 2,
        }
    }

    #[test]
    fn only_explicit_local_types_are_selected() {
        let mut rows = vec![entry("/", "ext4"), entry("/with spaces", "xfs")];
        let all = select(rows.clone());
        assert!(!all.p_filtered);
        assert_eq!(all.p_volumes.len(), 2);
        for kind in ["autofs", "nfs4", "cifs", "fuse.sshfs", "proc", "other"] {
            rows.push(entry(&format!("/{kind}"), kind));
        }
        rows.push(entry("relative", "ext4"));
        let partial = select(rows);
        assert!(partial.p_filtered);
        assert_eq!(partial.p_volumes.len(), 2);
        let last = &partial.p_volumes.as_slice()[1];
        assert_eq!(last.p_root.to_str(), Some("/with spaces"));
        assert_eq!(last.p_filesystem.as_deref(), Some("xfs"));
    }

    #[test]
    fn a_local_layer_hidden_by_another_mount_is_skipped_in_either_order() {
        let mut rows = vec![entry("/data", "xfs"), entry("/data", "nfs")];
        for _ in 0..2 {
            let listing = select(rows.clone());
            assert!(listing.p_filtered);
            assert_eq!(listing.p_volumes.len(), 0);
            rows.reverse();
        }
    }
}
