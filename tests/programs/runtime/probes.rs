#![allow(dead_code)]
include!("../../../bootstrap/runtime.rs");
include!("../../../bootstrap/system.rs");

#[cfg(target_os = "linux")]
#[test]
fn mount_paths_preserve_bytes_and_kernel_escapes() {
    use std::os::unix::ffi::OsStrExt;
    let m = parse_mount(b"9 1 8:2 / /test\\040dir\\134x\xff rw shared:1 - ext4 /dev/a rw".to_vec()).unwrap();
    assert_eq!(m.p_target.as_os_str().as_bytes(), b"/test dir\\x\xff");
    assert_eq!((m.p_major, m.p_minor), (8, 2));
}
#[test]
fn deadline_can_expire_while_worker_is_blocked() {
    let (tx, rx) = std::sync::mpsc::channel();
    assert!(bounded_probe(5, move || {
        rx.recv().unwrap();
        Ok(())
    })
    .is_err());
    tx.send(()).unwrap();
    assert_eq!(bounded_probe(1000, || Ok(7)).unwrap(), 7);
}

#[test]
fn space_queries_cover_files_directories_and_missing_paths() {
    let root = std::env::temp_dir().join(format!("rustv-volume-{}-音", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let file = root.join("résumé.txt");
    std::fs::write(&file, b"").unwrap();
    let direct = block_on(rv_space(file)).unwrap();
    let bounded = block_on(rv_space_with_timeout(root.clone(), 5000)).unwrap();
    assert!(direct.p_unit > 0 && direct.p_blocks > 0);
    assert_eq!(direct.p_unit, bounded.p_unit);
    assert_eq!(direct.p_blocks, bounded.p_blocks);
    assert!(bounded.p_available <= bounded.p_free);
    #[cfg(windows)]
    {
        assert_eq!(direct.p_unit, 1);
        assert_eq!(
            (
                direct.p_files,
                direct.p_files_free,
                direct.p_files_available
            ),
            (0, 0, 0)
        );
    }
    #[cfg(unix)]
    assert!(direct.p_files_available <= direct.p_files_free);
    let missing = root.join("missing");
    assert!(block_on(rv_space(missing.clone())).is_err());
    assert!(block_on(rv_space_with_timeout(missing, 5000)).is_err());
    assert!(block_on(rv_space_with_timeout(root.clone(), 0)).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn native_paths_keep_their_bytes_and_reject_interior_nuls() {
    use std::os::unix::ffi::OsStrExt;
    let root = std::env::temp_dir();
    let path = root.join(format!("rustv-space-{}", std::process::id()));
    let path = path.with_extension(std::ffi::OsStr::from_bytes(b"\xff"));
    let file = std::fs::File::create_new(&path).unwrap();
    let direct = query_space(&path);
    drop(file);
    std::fs::remove_file(&path).unwrap();
    let direct = direct.unwrap();
    let expected = query_space(&root).unwrap();
    assert_eq!(direct.p_unit, expected.p_unit);
    assert_eq!(direct.p_blocks, expected.p_blocks);
    let nul = root.join(std::ffi::OsStr::from_bytes(b".\0child"));
    assert_eq!(rustv_sys::statvfs(&nul).unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(rustv_sys::statvfs(&path).unwrap_err().kind(), std::io::ErrorKind::NotFound);
}
