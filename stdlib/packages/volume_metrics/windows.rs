// SPDX-License-Identifier: GPL-3.0-only
use super::{Listing, Volume};

#[cfg(windows)]
pub(super) fn list() -> Result<Listing, String> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};

    // SAFETY: GetLogicalDrives has no pointer arguments.
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(select(mask, |root| {
        // SAFETY: root is a NUL-terminated wide X:\ path for this call.
        unsafe { GetDriveTypeW(root.as_ptr()) }
    }))
}

fn select(mask: u32, kind: impl Fn(&[u16; 4]) -> u32) -> Listing {
    // GetDriveTypeW constants from WinBase.h.
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_RAMDISK: u32 = 6;
    let mut volumes = Vec::new();
    let mut filtered = false;
    for byte in b'A'..=b'Z' {
        if mask & (1 << (byte - b'A')) == 0 {
            continue;
        }
        let root = [u16::from(byte), b':' as u16, b'\\' as u16, 0];
        if !matches!(kind(&root), DRIVE_FIXED | DRIVE_RAMDISK) {
            filtered = true;
            continue;
        }
        volumes.push(Volume {
            p_root: format!("{}:\\", char::from(byte)).into(),
            p_filesystem: None,
        });
    }
    Listing::new(volumes, filtered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_and_ram_roots_only_in_drive_letter_order() {
        let listed = select((1 << 2) | (1 << 25), |root| {
            assert_eq!(root[1..], [58, 92, 0]);
            match root[0] as u8 {
                b'C' => 3,
                b'Z' => 6,
                _ => panic!("queried a drive outside the mask"),
            }
        });
        let rows = listed.p_volumes.as_slice();
        assert!(!listed.p_filtered);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].p_root.to_str(), Some("C:\\"));
        assert_eq!(rows[1].p_root.to_str(), Some("Z:\\"));
        for code in [0, 1, 2, 4, 5, 7] {
            let skipped = select(1, |_| code);
            assert!(skipped.p_filtered);
            assert_eq!(skipped.p_volumes.len(), 0);
        }
    }
}
