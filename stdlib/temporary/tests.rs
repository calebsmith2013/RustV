// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::fs;

fn scratch() -> Entry {
    Entry::directory(&std::env::temp_dir(), "rustv-test-").unwrap()
}

#[test]
fn collision_retries_with_fresh_bytes_and_preserves_the_first_file() {
    let parent = scratch();
    let existing = parent.path().join("item-00000000000000000000000000000001");
    fs::write(&existing, b"keep").unwrap();
    let mut draws = 0;
    let temp = id::rv_temporary(
        parent.path().to_owned(),
        "item-".into(),
        "".into(),
        false,
        || {
            draws += 1;
            Ok(id::rv_Suffix(0, draws))
        },
        |path| match File::create_new(path) {
            Ok(file) => Ok(Some(Arc::new(file))),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(None),
            Err(e) => Err(e.to_string()),
        },
    )
    .unwrap();
    assert_eq!(draws, 2);
    let created = parent.path().join("item-00000000000000000000000000000002");
    assert_eq!(temp.p_name, created);
    assert!(created.is_file());
    id::rv_discard(temp).unwrap();
    assert!(!created.exists());
    assert_eq!(fs::read(existing).unwrap(), b"keep");
}

#[test]
fn retries_only_collisions_and_stops_when_full() {
    let parent = scratch();
    let mut attempts = 0;
    let result = id::rv_temporary(
        parent.path().to_owned(),
        "".into(),
        "".into(),
        true,
        || Ok(id::rv_Suffix(u64::MAX, 0)),
        |name| {
            assert_eq!(name, parent.path().join("ffffffffffffffff0000000000000000"));
            attempts += 1;
            Ok(None)
        },
    );
    assert_eq!(result.err().unwrap(), "too many temporary name collisions");
    assert_eq!(attempts, 128);
    let result = id::rv_temporary(
        parent.path().to_owned(),
        "".into(),
        "".into(),
        false,
        || Err("entropy unavailable".into()),
        |_| panic!("must stop before creation"),
    );
    assert_eq!(result.err().unwrap(), "entropy unavailable");
    let mut calls = 0;
    let error = Entry::create(parent.path(), "", "", false, |_| {
        calls += 1;
        Err(io::ErrorKind::PermissionDenied.into())
    });
    assert_eq!(calls, 1);
    assert_eq!(error.err().unwrap().kind(), io::ErrorKind::PermissionDenied);
    assert!(parent.path().read_dir().unwrap().next().is_none());
}

#[test]
fn name_must_remain_one_component() {
    let parent = scratch();
    for prefix in ["../", "..\\", "x:y", "x\0y"] {
        let result = Entry::create(parent.path(), prefix, "", false, |_| panic!("bad prefix"));
        assert!(result.is_err());
        let result = Entry::create(parent.path(), "", prefix, true, |_| panic!("bad suffix"));
        assert!(result.is_err());
    }
}

#[test]
fn staging_suffix_survives_publication_or_cleanup() {
    let parent = scratch();
    let stage = Entry::directory_with_suffix(parent.path(), ".gitbox-clone-", ".partial").unwrap();
    let path = stage.path().to_owned();
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with(".gitbox-clone-") && name.ends_with(".partial"));
    let target = parent.path().join("checkout");
    fs::rename(&path, &target).unwrap();
    fs::create_dir(&path).unwrap();
    drop(stage);
    assert!(target.is_dir());
    assert!(path.is_dir());
}

#[test]
fn failure_to_capture_identity_never_enables_cleanup() {
    let parent = scratch();
    let mut path = PathBuf::new();
    let result = Entry::create(parent.path(), "", "", true, |name| {
        path = name.to_owned();
        File::create_new(name).map(Some)
    });
    assert!(result.is_err());
    assert!(path.is_file());
}

#[test]
fn identity_follows_a_hard_link_but_owns_only_the_original_name() {
    let holding = scratch();
    let file = Entry::file(holding.path()).unwrap();
    let original = file.path().to_owned();
    let alias = holding.path().join("alias");
    fs::hard_link(&original, &alias).unwrap();
    assert!(file.matches(&alias).unwrap());
    assert!(id::rv_capture(original.clone(), true).is_err());
    assert!(id::rv_capture(holding.path().to_owned(), false).is_err());
    file.close().unwrap();
    assert!(!original.exists());
    assert!(alias.is_file());
}

#[test]
fn ownership_requires_the_entire_identifier_and_a_live_path() {
    let directory = scratch();
    let original = directory.path().to_owned();
    let identity = &directory.0.as_ref().unwrap().p_original;
    assert!(id::rv_owned(identity.clone(), original.clone()));
    assert!(!id::rv_owned(identity.clone(), original.join("missing")));
    for field in 0..4 {
        let mut changed = identity.clone();
        let info = &mut changed.p_info;
        match field {
            0 => info.p_volume ^= 1,
            1 => info.p_low ^= 1,
            2 => info.p_high ^= 1,
            _ => info.p_wide = !info.p_wide,
        }
        assert!(!id::rv_owned(changed, original.clone()));
    }
}

#[cfg(unix)]
#[test]
fn parent_need_not_be_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let root = scratch();
    let raw = root.path().join(std::ffi::OsStr::from_bytes(b"a\xff"));
    // Even a filesystem that rejects the name must receive its exact bytes.
    let mut observed = None;
    let result = Entry::create(&raw, "", "", false, |path| {
        observed = path.parent().map(Path::to_owned);
        Err(io::ErrorKind::PermissionDenied.into())
    });
    assert!(result.is_err());
    assert_eq!(observed.as_ref(), Some(&raw));

    let parent = match fs::create_dir(&raw) {
        Ok(()) => raw,
        Err(e) => {
            // Some macOS volumes only accept well-formed UTF-8.
            assert!(cfg!(target_os = "macos") && e.raw_os_error() == Some(92), "{e}");
            let unicode = root.path().join("雪");
            fs::create_dir(&unicode).unwrap();
            unicode
        }
    };
    let file = Entry::file(&parent).unwrap();
    assert_eq!(file.path().parent(), Some(parent.as_path()));
    file.close().unwrap();
    assert!(parent.read_dir().unwrap().next().is_none());
}

use crate::NamedFile;
use std::io::Write;

#[test]
fn publishes_only_to_the_requested_name() {
    let parent = scratch();
    let target = parent.path().join("target");
    fs::write(&target, b"old").unwrap();
    let mut staged = NamedFile::new_in(parent.path()).unwrap();
    let name = staged.path().to_owned();
    staged.write_all(b"blocked").unwrap();
    let error = staged.persist_noclobber(&target).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert!(!name.exists());
    assert_eq!(fs::read(&target).unwrap(), b"old");

    let mut replacement = NamedFile::new_in(parent.path()).unwrap();
    let name = replacement.path().to_owned();
    replacement.write_all(b"new").unwrap();
    replacement.persist(&target).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"new");
    assert!(!name.exists());
    assert_eq!(parent.path().read_dir().unwrap().count(), 1);
}

#[test]
fn swapped_staging_file_is_never_published_or_removed() {
    let parent = scratch();
    let target = parent.path().join("target");
    for replace in [false, true] {
        if replace {
            fs::write(&target, b"keep").unwrap();
        }
        let mut staged = NamedFile::new_in(parent.path()).unwrap();
        staged.write_all(b"ours").unwrap();
        let name = staged.path().to_owned();
        let moved = name.with_extension("moved");
        fs::rename(&name, &moved).unwrap();
        fs::write(&name, b"theirs").unwrap();
        if replace {
            assert!(staged.persist(&target).is_err());
            assert_eq!(fs::read(&target).unwrap(), b"keep");
        } else {
            assert!(staged.persist_noclobber(&target).is_err());
            assert!(!target.exists());
        }
        assert_eq!(fs::read(&name).unwrap(), b"theirs");
        assert_eq!(fs::read(&moved).unwrap(), b"ours");
    }
}

#[test]
fn competing_publishers_have_one_winner() {
    let parent = scratch();
    let target = parent.path().join("published");
    let start = Arc::new(std::sync::Barrier::new(8));
    let mut jobs = vec![];
    for id in 0..8 {
        let mut stage = NamedFile::new_in(parent.path()).unwrap();
        stage.write_all(&[id; 4096]).unwrap();
        let target = target.clone();
        let start = start.clone();
        jobs.push(std::thread::spawn(move || {
            start.wait();
            (id, stage.persist_noclobber(target))
        }));
    }
    let mut winners = vec![];
    for task in jobs {
        match task.join().unwrap() {
            (id, Ok(())) => winners.push(id),
            (_, Err(e)) => assert_eq!(e.kind(), io::ErrorKind::AlreadyExists),
        }
    }
    assert_eq!(winners.len(), 1);
    assert_eq!(fs::read(&target).unwrap(), [winners[0]; 4096]);
    assert_eq!(parent.path().read_dir().unwrap().count(), 1);
}

#[test]
fn fallback_links_only_after_an_unsupported_rename() {
    use id::rv_Install::*;
    let parent = scratch();
    let target = parent.path().join("target");
    let mut staged = NamedFile::new_in(parent.path()).unwrap();
    staged.write_all(b"payload").unwrap();
    let staged = staged.into_entry();
    let entry = staged.entry().clone();
    let moved = id::rv_publish(entry, target.clone(), false, |op, from, to| match op {
        v_Exclusive => Ok(false),
        v_Link => fs::hard_link(from, to)
            .map(|()| true)
            .map_err(|e| e.to_string()),
        v_Replace => panic!("must not replace"),
    })
    .unwrap();
    assert!(!moved);
    assert!(staged.path().is_file());
    drop(staged);
    assert_eq!(fs::read(target).unwrap(), b"payload");
    assert_eq!(parent.path().read_dir().unwrap().count(), 1);
}

#[test]
fn a_collision_is_final_and_cannot_request_a_link() {
    use id::rv_Install::*;
    let parent = scratch();
    let entry = Entry::file(parent.path()).unwrap();
    let result = id::rv_publish(
        entry.entry().clone(),
        parent.path().join("collision"),
        false,
        |op, _, _| {
            assert!(matches!(op, v_Exclusive));
            Err("already exists".to_owned())
        },
    );
    assert_eq!(result, Err("already exists".to_owned()));
}

#[test]
fn invalid_modes_leave_no_file() {
    let parent = scratch();
    for mode in [0o1000, 0o7777, u64::MAX] {
        assert_eq!(
            NamedFile::with_mode(parent.path(), mode)
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }
    assert!(parent.path().read_dir().unwrap().next().is_none());
}

#[cfg(unix)]
#[test]
fn mode_does_not_require_read_access_for_publication() {
    use std::os::unix::fs::PermissionsExt;
    let parent = scratch();
    let mut staged = NamedFile::with_mode(parent.path(), 0).unwrap();
    staged.write_all(b"content").unwrap();
    let target = parent.path().join("target");
    staged.persist(&target).unwrap();
    let metadata = fs::metadata(target).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o777, 0);
    assert_eq!(metadata.len(), 7);
}

#[test]
fn anonymous_is_private_and_seekable_until_last_close() {
    use std::io::{Read, Seek, Write};
    let parent = scratch();
    for fallback in [false, true] {
        let mut file = if fallback {
            let handle = id::rv_anonymous(
                parent.path().to_owned(),
                cfg!(windows),
                |_| Ok(None),
                |p| anonymous::staged(&p).map_err(|e| e.to_string()),
            )
            .unwrap();
            Arc::try_unwrap(handle).unwrap()
        } else {
            anonymous::anonymous_in(parent.path()).unwrap()
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = file.metadata().unwrap();
            assert_eq!(meta.nlink(), 0);
            assert_eq!(meta.mode() & 0o077, 0);
            assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 0);
        }
        #[cfg(windows)]
        {
            let entry = fs::read_dir(parent.path())
                .unwrap()
                .next()
                .unwrap()
                .unwrap();
            assert!(File::open(entry.path()).is_err());
        }
        file.write_all(b"private").unwrap();
        let mut other = file.try_clone().unwrap();
        drop(file);
        other.rewind().unwrap();
        let mut contents = String::new();
        other.read_to_string(&mut contents).unwrap();
        assert_eq!(contents, "private");
        drop(other);
        assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 0);
    }
}

#[test]
fn anonymous_denial_never_retries_with_a_name() {
    let parent = scratch();
    let error = id::rv_anonymous(
        parent.path().to_owned(),
        false,
        |_| Err("denied".into()),
        |_| panic!("unexpected fallback"),
    );
    assert_eq!(error.unwrap_err(), "denied");
    let regular = parent.path().join("ordinary");
    fs::write(&regular, b"keep").unwrap();
    assert!(anonymous::anonymous_in(&regular).is_err());
    assert_eq!(fs::read(&regular).unwrap(), b"keep");
    assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn anonymous_fallback_never_unlinks_a_replacement() {
    let parent = scratch();
    let original = parent.path().join("original");
    let result = id::rv_anonymous(
        parent.path().to_owned(),
        false,
        |_| Ok(None),
        |p| {
            let entry = anonymous::staged(&p).unwrap();
            fs::rename(&entry.p_name, &original).unwrap();
            fs::write(&entry.p_name, b"keep").unwrap();
            Ok(entry)
        },
    );
    assert!(result.is_err());
    assert_eq!(fs::metadata(&original).unwrap().len(), 0);
    let names: Vec<_> = fs::read_dir(parent.path())
        .unwrap()
        .map(|p| p.unwrap().path())
        .filter(|p| p != &original)
        .collect();
    assert_eq!(names.len(), 1);
    assert_eq!(fs::read(&names[0]).unwrap(), b"keep");
}

#[test]
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn publishing_does_not_truncate_names_at_nul() {
    let parent = scratch();
    let path = |name: &str| parent.path().join(name);
    let source = path("source");
    let destination = path("target");
    fs::write(&source, b"original").unwrap();
    for (from, to) in [
        (path("source\0hidden"), destination.clone()),
        (source.clone(), path("target\0hidden")),
    ] {
        assert_eq!(publish_new(&from, &to).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(fs::read(&source).unwrap(), b"original");
        assert!(!destination.exists());
    }
}

#[test]
fn native_entropy_respects_slice_boundaries() {
    for n in [0, 1, 16, 255, 256, 257, 65537] {
        let mut bytes = vec![0x5a; n + 2];
        entropy::fill(&mut bytes[1..=n]).unwrap();
        assert_eq!(bytes[0], 0x5a);
        assert_eq!(bytes[n + 1], 0x5a);
    }
}

#[test]
#[cfg(target_os = "linux")]
fn capture_never_follows_the_last_link() {
    use std::os::unix::fs::symlink;
    let parent = scratch();
    let file = Entry::file(parent.path()).unwrap();
    let link = parent.path().join("alias");
    symlink(file.path(), &link).unwrap();
    let opened = id::rv_open_entry(link.clone()).unwrap();
    assert!(opened.metadata().unwrap().is_symlink());
    assert!(id::rv_capture(link, false).is_err());
    file.verify().unwrap();
}
