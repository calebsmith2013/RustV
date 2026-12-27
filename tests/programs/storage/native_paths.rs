// SPDX-License-Identifier: GPL-3.0-only
//! Native spelling is stronger than Path equality. Compare the returned
//! units, including repeated separators and names outside Unicode.
use rustv_modules::fs;
use std::{
    ffi::OsString,
    future::Future,
    path::{Path, PathBuf},
    task::{Context, Poll, Waker},
};

fn ready<T>(operation: impl Future<Output = T>) -> T {
    let mut cx = Context::from_waker(Waker::noop());
    let Poll::Ready(value) = std::pin::pin!(operation).poll(&mut cx) else {
        panic!("lexical path operation unexpectedly waited for I/O")
    };
    value
}

fn check(name: &Path, base: &Path) {
    let path = name.to_path_buf();
    let other = base.to_path_buf();
    let parent = ready(fs::rv_parent(path.clone()));
    assert_eq!(parent.as_deref().map(Path::as_os_str), name.parent().map(Path::as_os_str), "parent {name:?}");
    for (op, got, native) in [
        ("file name", ready(fs::rv_file_name(path.clone())), name.file_name()),
        ("stem", ready(fs::rv_file_stem(path.clone())), name.file_stem()),
        ("extension", ready(fs::rv_extension(path.clone())), name.extension()),
    ] {
        assert_eq!(got.as_deref().map(Path::as_os_str), native, "{op} {name:?}");
    }
    assert_eq!(ready(fs::rv_empty(path.clone())), name.as_os_str().is_empty());
    assert_eq!(ready(fs::rv_os_equal(path.clone(), other.clone())), name.as_os_str() == base.as_os_str());
    let relative = ready(fs::rv_relative_to(path.clone(), other.clone()));
    assert_eq!(relative.as_deref().map(Path::as_os_str),
               name.strip_prefix(base).ok().map(Path::as_os_str), "strip {base:?} from {name:?}");
    let joined = base.join(name);
    assert_eq!(ready(fs::rv_join_path(other.clone(), path.clone())).as_os_str(),
               joined.as_os_str(), "join {base:?} and {name:?}");
    if let Some(word) = name.to_str() {
        assert_eq!(ready(fs::rv_join(other.clone(), word.into())).as_os_str(),
                   joined.as_os_str(), "text join {base:?} and {word:?}");
    }
    assert_eq!(ready(fs::rv_with_file_name(other.clone(), path.clone())).as_os_str(),
               base.with_file_name(name).as_os_str(), "replace file name of {base:?} with {name:?}");
    let mut expected = base.as_os_str().to_owned();
    expected.push(name);
    assert_eq!(ready(fs::rv_append_os(other, path)).as_os_str(), expected.as_os_str());
}

fn raw_name() -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec(vec![0xff, b'.', 0x80])
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        OsString::from_wide(&[0xd800, 46, 0xdc00])
    }
    #[cfg(not(any(unix, windows)))]
    OsString::from("雪.λ")
}

#[test]
fn native_components_and_joins() {
    let names = [
        "", ".", "..", "...", "./", "./.", ".//.", ".//a", ".././", "a/..", "a//b", "a/./b/./",
        "a/b/c", "a/b/", "a/../b", "x", ".hidden", ".env.local", "name.", "file..", "λ.🍁", "\0",
        "/", "//", "///.", "/.//a", "/a//b", "/a/../b", "C:", "c:", "C:.", "C:./", "C:name", "C:./name/child", "C:././", "C:..",
        r"C:\", r"c:\root", r"C:/root/..", r"C:\root\file.ext", r"\", r"\file", r"\\host",
        r"\\host\share", r"\\host\share\x", r"\\.\disk", r"\\?\C:", r"\\?\C:\", r"\\?\C:\a\.\b",
        r"\\?\C:\a/b", r"\\?\UNC\host\share", r"\\?\UNC\host\share\a\..", r"\\?\opaque\path",
    ];
    let invalid = raw_name();
    let mut paths: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
    paths.push(PathBuf::from(&invalid));
    paths.push(Path::new("raw").join(&invalid));
    paths.push(Path::new(&invalid).join("leaf"));
    for base in &paths {
        for name in &paths { check(name, base); }
    }
}

#[test]
fn repeated_separators_and_dots() {
    let units = [".", "/", "\\", "x"];
    for mut n in 0..4usize.pow(6) {
        let mut spelling = String::new();
        for _ in 0..6 {
            spelling.push_str(units[n % 4]);
            n /= 4;
        }
        let path = Path::new(&spelling);
        check(path, Path::new(&spelling[..3]));
        check(path, path);
        check(Path::new(".."), path);
    }
}

#[test]
fn native_text_views() {
    for path in [raw_name(), OsString::from("a\0β/😄"), OsString::new()] {
        check_text(&path);
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        for a in 0..=255 {
            for b in 0..=255 {
                check_text(&OsString::from_vec(vec![a, b, 0x80, b'/', 0xf0, 0x90]));
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        for unit in 0..=u16::MAX {
            check_text(&OsString::from_wide(&[0xd800, unit, 0xdc00, 0xdbff]));
        }
    }
}

fn check_text(value: &OsString) {
    let path = PathBuf::from(value);
    assert_eq!(ready(fs::rv_display(path.clone())), path.display().to_string(), "{value:?}");
    assert_eq!(ready(fs::rv_to_text(path.clone())).as_deref(), value.to_str(), "{value:?}");
}

// Only the child receives these values. Other parallel tests can keep
// reading their own environment without global mutation.
#[test]
fn inherited_environment() {
    use rustv_modules::env;
    const CHILD: &str = "RUSTV_TEST_ENV_PARENT_PID";
    if let Some(parent) = std::env::var_os(CHILD) {
        let pid = ready(env::rv_process_id());
        assert_eq!(pid, u64::from(std::process::id()));
        assert_ne!(parent, OsString::from(pid.to_string()));
        assert_eq!(ready(env::rv_os()), std::env::consts::OS);
        assert_eq!(ready(env::rv_temp_dir()).as_os_str(), std::env::temp_dir().as_os_str());
        for key in ["RV_MISSING", "RV_EMPTY", "RV_RAW", "RV_É", "RV_DUP", "RV_DUP=a"] {
            let expect = if key == "RV_DUP=a" { None } else { std::env::var_os(key) };
            let raw = ready(env::rv_path(key.to_owned()));
            assert_eq!(raw.as_deref().map(Path::as_os_str), expect.as_deref());
            assert_eq!(ready(env::rv_get(key.to_owned())).as_deref(), expect.as_deref().and_then(|s| s.to_str()));
        }
        assert!(ready(env::rv_path("RV_EMPTY".into())).is_some());
        #[cfg(any(unix, windows))]
        {
            assert!(ready(env::rv_path("RV_RAW".into())).is_some());
            assert!(ready(env::rv_get("RV_RAW".into())).is_none());
        }
        return;
    }
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child.args(["--exact", "inherited_environment"])
        .env(CHILD, std::process::id().to_string())
        .env_remove("RV_MISSING")
        .env("RV_EMPTY", "")
        .env("RV_É", "相//対/🌱=a=b")
        .env("RV_DUP", "a=b");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        child.env("RV_RAW", OsString::from_vec(vec![b'/', 0xff, b'/', b'/']));
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        child.env("RV_RAW", OsString::from_wide(&[0xd800, 0x005c, 0x0061]));
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::os::unix::ffi::OsStringExt;
        for value in [
            OsString::from_vec(vec![b'/', 0xfe, b'/', b'/']),
            OsString::from("tmp //dir/相対/"),
            OsString::new(),
        ] {
            assert!(child.env("TMPDIR", value).status().unwrap().success());
        }
        child.env_remove("TMPDIR");
    }
    assert!(child.status().unwrap().success());
}

#[cfg(unix)]
#[test]
fn scoped_reads_check_all_components_before_returning_a_file() {
    use rustv_std::unix::open_under;
    use std::{io::Read, os::unix::fs::symlink};

    let temp = rustv_std::block_on(fs::rv_temporary()).unwrap();
    let root = temp.p_path.join("scope");
    let subdir = root.join("sub");
    std::fs::create_dir_all(&subdir).unwrap();
    std::fs::write(subdir.join("data"), b"kept").unwrap();
    symlink("sub", root.join("alias")).unwrap();
    symlink("data", subdir.join("link")).unwrap();
    symlink(&root, temp.p_path.join("other")).unwrap();
    for path in ["", "sub", "sub/../sub/data", "/sub/data", "alias/data", "sub/link", "gone/data"] {
        assert!(open_under(&root, Path::new(path)).is_err(), "{path}");
    }
    assert!(open_under(&temp.p_path.join("other"), Path::new("sub/data")).is_err());
    #[cfg(target_os = "linux")]
    {
        assert!(std::process::Command::new("mkfifo").arg(subdir.join("pipe")).status().unwrap().success());
        assert!(open_under(&root, Path::new("sub/pipe")).is_err());
    }
    let mut file = open_under(&root, Path::new("sub/data")).unwrap();
    std::fs::rename(&subdir, root.join("saved")).unwrap();
    std::fs::create_dir(&subdir).unwrap();
    std::fs::write(subdir.join("data"), b"replacement").unwrap();
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"kept");
}
