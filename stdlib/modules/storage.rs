// SPDX-License-Identifier: GPL-3.0-only
//! Small, named text saves. Native apps use a locked file per namespace.
//! Browser players exchange snapshots at frame boundaries. Replays always
//! start with fresh memory and never overwrite live progress.
use rustv_std::{worker, RvList};
use std::{collections::BTreeMap, sync::Mutex};

type Slots = BTreeMap<String, String>;
pub(crate) type Saves = BTreeMap<String, Slots>;
const MAX_NAMESPACES: usize = 16;
const MAX_SLOTS: usize = 128;
const MAX_VALUE: usize = 32 * 1024;
const MAX_DATA: usize = 128 * 1024;

fn name(input: &str) -> Result<(), String> {
    if !(1..=64).contains(&input.len())
        || !input.as_bytes()[0].is_ascii_alphanumeric()
        || !input
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        return Err("storage names need 1 to 64 lowercase ASCII letters, digits, dots, dashes or underscores, starting with a letter or digit".into());
    }
    Ok(())
}

fn validate(slots: &Slots) -> Result<usize, String> {
    if slots.len() > MAX_SLOTS {
        return Err("storage exceeds 128 slots".into());
    }
    let mut total = 0;
    for (key, value) in slots {
        name(key)?;
        if value.len() > MAX_VALUE {
            return Err("storage value exceeds 32 KiB".into());
        }
        total += key.len() + value.len();
    }
    if total > MAX_DATA {
        return Err("storage exceeds 128 KiB".into());
    }
    Ok(total)
}

fn budget(saves: &Saves) -> Result<(), String> {
    if saves.len() > MAX_NAMESPACES {
        return Err("a session can use up to 16 storage namespaces".into());
    }
    let mut total = 0;
    for (app, slots) in saves {
        name(app)?;
        total += validate(slots)?;
    }
    if total > MAX_DATA {
        return Err("session storage exceeds 128 KiB".into());
    }
    Ok(())
}

struct Session {
    saves: Saves,
    persistent: bool,
    changed: bool,
}

static SESSION: Mutex<Session> = Mutex::new(Session {
    saves: BTreeMap::new(),
    persistent: false,
    changed: false,
});

#[cfg(target_family = "wasm")]
pub(crate) fn restore(snapshot: Option<&str>) -> bool {
    // Keep damaged data untouched. Start a temporary session and let the
    // player warn the user instead of overwriting it with a new game.
    let saves = snapshot
        .filter(|s| s.len() <= MAX_DATA * 6 + 16 * 1024)
        .and_then(|s| serde_json::from_str::<Saves>(s).ok())
        .filter(|saved| budget(saved).is_ok());
    let Ok(mut session) = SESSION.lock() else {
        return false;
    };
    let restored = snapshot.is_none() || saves.is_some();
    *session = Session {
        persistent: saves.is_some(),
        saves: saves.unwrap_or_default(),
        changed: false,
    };
    restored
}

#[cfg(target_family = "wasm")]
pub(crate) fn take_changes() -> Option<Saves> {
    let mut state = SESSION.lock().ok()?;
    if state.persistent && std::mem::take(&mut state.changed) {
        Some(state.saves.clone())
    } else {
        None
    }
}

#[cfg(any(unix, windows))]
fn ephemeral() -> bool {
    [
        "RUSTV_LANTERN_PREVIEW_FILE",
        "RUSTV_LANTERN_RECORD",
        "RUSTV_LANTERN_REPLAY",
    ]
    .iter()
    .any(|key| std::env::var_os(key).is_some())
}

#[cfg(any(unix, windows))]
fn directory() -> std::io::Result<std::path::PathBuf> {
    use std::{env, io, path::PathBuf};
    let base = if let Some(value) = env::var_os("RUSTV_STORAGE_DIR") {
        PathBuf::from(value)
    } else {
        #[cfg(target_os = "macos")]
        {
            let home = env::var_os("HOME").ok_or_else(|| io::Error::other("missing HOME"))?;
            PathBuf::from(home).join("Library/Application Support")
        }
        #[cfg(not(target_os = "macos"))]
        super::private_state::data_home()?
    };
    if !base.is_absolute() {
        return Err(io::Error::other(
            "storage requires an absolute data directory",
        ));
    }
    let root = base.join("rustv-saves");
    super::private_state::directory(&root)?;
    Ok(root)
}

#[cfg(any(unix, windows))]
fn on_disk<T>(
    app: &str,
    operation: impl FnOnce(&mut Slots) -> Result<(T, bool), String>,
) -> Result<T, String> {
    use super::private_state::{lockfile, publish, read_regular};
    use std::io;
    let problem = |e: io::Error| format!("storage for {app}: {e}");
    let root = directory().map_err(problem)?;
    let lock = lockfile(root.join(format!("app-{app}.lock"))).map_err(problem)?;
    lock.lock().map_err(problem)?;
    let path = root.join(format!("app-{app}.json"));
    // JSON may expand a control character to a six-byte escape.
    let mut slots = match read_regular(&path, MAX_DATA * 6 + 2048) {
        Ok(bytes) => serde_json::from_slice::<Slots>(&bytes)
            .map_err(|_| format!("invalid saved data for {app}"))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Slots::new(),
        Err(e) => return Err(problem(e)),
    };
    validate(&slots)?;
    let (value, changed) = operation(&mut slots)?;
    if changed {
        validate(&slots)?;
        let data = serde_json::to_vec(&slots).map_err(|e| e.to_string())?;
        publish(&path, &data).map_err(problem)?;
    }
    Ok(value)
}

fn access<T>(
    app: &str,
    operation: impl FnOnce(&mut Slots) -> Result<(T, bool), String>,
) -> Result<T, String> {
    name(app)?;
    #[cfg(any(unix, windows))]
    if !ephemeral() {
        return on_disk(app, operation);
    }
    let mut session = SESSION.lock().map_err(|_| "storage unavailable")?;
    let mut slots = session.saves.get(app).cloned().unwrap_or_default();
    let (value, changed) = operation(&mut slots)?;
    if changed {
        let mut next = session.saves.clone();
        if slots.is_empty() {
            next.remove(app);
        } else {
            next.insert(app.to_owned(), slots);
        }
        budget(&next)?;
        session.saves = next;
        session.changed = true;
    }
    Ok(value)
}

pub async fn rv_persistent() -> bool {
    #[cfg(any(unix, windows))]
    if !ephemeral() {
        return true;
    }
    SESSION.lock().is_ok_and(|state| state.persistent)
}

pub async fn rv_load(app: String, key: String) -> Result<Option<String>, String> {
    name(&key)?;
    worker(move || access(&app, |slots| Ok((slots.get(&key).cloned(), false)))).await
}

pub async fn rv_keys(app: String) -> Result<RvList<String>, String> {
    worker(move || {
        access(&app, |slots| {
            Ok((RvList::new(slots.keys().cloned().collect()), false))
        })
    })
    .await
}

pub async fn rv_save(app: String, key: String, value: String) -> Result<(), String> {
    name(&key)?;
    if value.len() > MAX_VALUE {
        return Err("storage value exceeds 32 KiB".into());
    }
    worker(move || {
        access(&app, |slots| {
            let changed = slots.get(&key) != Some(&value);
            if changed {
                slots.insert(key, value);
            }
            Ok(((), changed))
        })
    })
    .await
}

pub async fn rv_remove(app: String, key: String) -> Result<bool, String> {
    name(&key)?;
    worker(move || {
        access(&app, |slots| {
            let removed = slots.remove(&key).is_some();
            Ok((removed, removed))
        })
    })
    .await
}

pub async fn rv_best(app: String, key: String, score: u64) -> Result<u64, String> {
    name(&key)?;
    worker(move || {
        access(&app, |slots| {
            if let Some(previous) = slots.get(&key) {
                let high = previous
                    .parse::<u64>()
                    .map_err(|_| "saved score must be an int")?;
                if high >= score {
                    return Ok((high, false));
                }
            }
            slots.insert(key, score.to_string());
            Ok((score, true))
        })
    })
    .await
}
