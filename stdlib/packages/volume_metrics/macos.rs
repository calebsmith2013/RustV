// SPDX-License-Identifier: GPL-3.0-only
use super::rustv;
use std::{ffi::OsString, mem, os::unix::ffi::OsStringExt, path::PathBuf};
#[cfg(target_os = "macos")]
use {super::{listing, Listing}, std::{io, ptr, sync::Arc}};

// Darwin's 64-bit inode layout. Keep unused fields opaque and retain
// the full native stride when asking for more than one row. Compare
// with the installed system headers in tests/programs/packages/mount_layout.c.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct Mount {
    before_flags: [u64; 8],
    flags: u32,
    subtype: u32,
    kind: [u8; 16],
    path: [u8; 1024],
    after_path: [u8; 1056],
}

const _: () = {
    assert!(mem::size_of::<Mount>() == 2168 && mem::align_of::<Mount>() == 8);
    assert!(mem::offset_of!(Mount, flags) == 64);
    assert!(mem::offset_of!(Mount, kind) == 72);
    assert!(mem::offset_of!(Mount, path) == 88);
};

#[cfg(target_os = "macos")]
unsafe extern "C" {
    #[cfg_attr(any(target_arch = "x86", target_arch = "x86_64"), link_name = "getfsstat$INODE64")]
    fn getfsstat(rows: *mut Mount, bytes: i32, flags: i32) -> i32;
}

#[cfg(target_os = "macos")]
const MNT_NOWAIT: i32 = 2;

fn mount(row: &Mount) -> Result<rustv::rv__VolumeRoot, String> {
    let (end, label, local) = rustv::rv__volume_darwin(
        row.flags.into(), row.path.len() as u64, row.kind.len() as u64,
        |path, i| u64::from(if path { row.path[i as usize] } else { row.kind[i as usize] }),
    )?;
    let root = PathBuf::from(OsString::from_vec(row.path[..end as usize].to_vec()));
    let kind = label.and_then(|len| std::str::from_utf8(&row.kind[..len as usize]).ok());
    Ok(rustv::rv__VolumeRoot {
        p_absolute: root.is_absolute(),
        p_target: root,
        p_kind: kind.map(str::to_owned),
        p_local: local,
    })
}

#[cfg(target_os = "macos")]
pub(super) fn list() -> Result<Listing, String> {
    // SAFETY: a null buffer requests only the cached mount count.
    let count = unsafe { getfsstat(ptr::null_mut(), 0, MNT_NOWAIT) };
    if count < 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    rustv::rv__volume_table(count as u64, snapshot, |rows, i| mount(&rows[i as usize])).map(listing)
}

#[cfg(target_os = "macos")]
fn snapshot(capacity: u64) -> Result<(Arc<Vec<Mount>>, u64), String> {
    // SAFETY: Mount consists entirely of integer fields and byte arrays.
    let mut rows = vec![unsafe { mem::zeroed::<Mount>() }; capacity as usize];
    let bytes = i32::try_from(mem::size_of_val(rows.as_slice()))
        .map_err(|_| "mount table exceeds the local volume limit")?;
    // SAFETY: rows is aligned and owns bytes of writable storage.
    let n = unsafe { getfsstat(rows.as_mut_ptr(), bytes, MNT_NOWAIT) };
    if n < 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    Ok((Arc::new(rows), n as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    #[test]
    fn cached_names_preserve_bytes_and_use_the_native_stride() {
        let mut rows = [unsafe { mem::zeroed::<Mount>() }; 2];
        rows[0].flags = 0x1001;
        rows[0].path[..4].copy_from_slice(&[47, 255, 0, 65]);
        rows[0].kind[..4].copy_from_slice(b"apfs");
        rows[1].path[..2].copy_from_slice(b"/x");
        rows[1].kind[0] = 255;
        let first = mount(&rows[0]).unwrap();
        let next = mount(&rows[1]).unwrap();
        assert!(first.p_local && first.p_absolute && !next.p_local);
        assert_eq!(first.p_target.as_os_str().as_bytes(), &[47, 255]);
        assert_eq!(first.p_kind.as_deref(), Some("apfs"));
        assert_eq!(next.p_target, PathBuf::from("/x"));
        assert_eq!(next.p_kind, None);
        rows[1].path.fill(65);
        assert!(mount(&rows[1]).is_err());
        rows[1].path[0] = 0;
        assert!(mount(&rows[1]).is_err());
    }
}
