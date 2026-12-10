#![allow(dead_code)]
include!("../bootstrap/runtime.rs");
include!("../bootstrap/system.rs");

#[test]
fn mount_paths_preserve_bytes_and_kernel_escapes() {
    use std::os::unix::ffi::OsStrExt;
    let m = parse_mount(b"9 1 8:2 / /test\\040dir\\134x\xff rw shared:1 - ext4 /dev/a rw").unwrap();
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
