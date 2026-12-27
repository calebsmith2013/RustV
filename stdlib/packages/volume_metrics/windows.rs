// SPDX-License-Identifier: GPL-3.0-only
use super::{Listing, Volume};

#[cfg(windows)]
pub(super) fn list() -> Result<Listing, String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }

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
    let (roots, filtered) = super::rustv::rv__volume_drives(mask.into(), |root| {
        // The RustV walker supplies an ASCII drive letter, colon and
        // backslash. Keep the trailing NUL in the host buffer.
        let mut wide = [0u16; 4];
        for (slot, unit) in wide[..3].iter_mut().zip(root.encode_utf16()) {
            *slot = unit;
        }
        kind(&wide).into()
    });
    let volumes = roots.into_vec().into_iter().map(|root| Volume {
        p_root: root,
        p_filesystem: None,
    });
    Listing::new(volumes.collect(), filtered)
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
