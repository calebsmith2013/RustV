//! Authenticated local storage for explicitly supplied, named secrets.
use super::private_state::{directory, lockfile, publish};
#[cfg(unix)]
use super::private_state::data_home;
#[cfg(unix)]
use openssl::{
    rand::rand_bytes,
    symm::{Cipher, decrypt_aead, encrypt_aead},
};
use rustv_std::{RvList, RvMap, prelude::TaskFuture, worker};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{self, Read, Write},

    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

type Secrets = BTreeMap<String, String>;
#[cfg(unix)]
const MAGIC: &[u8] = b"RustV vault v1\0";
const LIMIT: usize = 8 * 1024 * 1024;
#[cfg(unix)]
fn private_read(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    let m = file.metadata()?;
    if !m.is_file() || m.uid() != rustix::process::geteuid().as_raw() || m.mode() & 0o077 != 0 {
        return Err(io::Error::other("invalid private vault file"));
    }
    let mut bytes = Vec::new();
    file.take((max + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::other("vault size limit exceeded"));
    }
    Ok(bytes)
}
#[cfg(unix)]
fn key(create: bool) -> io::Result<[u8; 32]> {
    let root = data_home()?.join("rustv/vault");
    directory(&root)?;
    let path = root.join("master.key");
    match private_read(&path, 32) {
        Ok(bytes) => bytes
            .try_into()
            .map_err(|_| io::Error::other("invalid vault key")),
        Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
            let mut bytes = [0; 32];
            rand_bytes(&mut bytes).map_err(io::Error::other)?;
            let mut file = tempfile::NamedTempFile::new_in(&root)?;
            file.write_all(&bytes)?;
            file.as_file().sync_all()?;
            match file.persist_noclobber(&path) {
                Ok(_) => {
                    File::open(root)?.sync_all()?;
                    Ok(bytes)
                }
                Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => key(false),
                Err(e) => Err(e.error),
            }
        }
        Err(e) => Err(e),
    }
}
#[cfg(unix)]
fn transaction<T>(
    dir: PathBuf,
    operation: impl FnOnce(&mut Secrets) -> io::Result<(T, bool)>,
) -> io::Result<T> {
    directory(&dir)?;
    let lock = lockfile(dir.join("vault.lock"))?;
    lock.lock()?;
    let path = dir.join("entries");
    let data = match private_read(&path, LIMIT + MAGIC.len() + 28) {
        Ok(data) => Some(data),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let mut store = Secrets::new();
    let mut master = None;
    if let Some(data) = data {
        let body = data
            .strip_prefix(MAGIC)
            .filter(|b| b.len() >= 28)
            .ok_or_else(|| io::Error::other("invalid vault header"))?;
        let k = key(false)?;
        let plain = decrypt_aead(
            Cipher::aes_256_gcm(),
            &k,
            Some(&body[..12]),
            MAGIC,
            &body[28..],
            &body[12..28],
        )
        .map_err(|_| io::Error::other("vault authentication failed"))?;
        store = serde_json::from_slice(&plain)?;
        master = Some(k);
    }
    let (result, changed) = operation(&mut store)?;
    if changed {
        let plain = serde_json::to_vec(&store)?;
        if plain.len() > LIMIT {
            return Err(io::Error::other("vault size limit exceeded"));
        }
        let k = match master {
            Some(k) => k,
            None => key(true)?,
        };
        let mut nonce = [0; 12];
        rand_bytes(&mut nonce).map_err(io::Error::other)?;
        let mut tag = [0; 16];
        let cipher = encrypt_aead(
            Cipher::aes_256_gcm(),
            &k,
            Some(&nonce),
            MAGIC,
            &plain,
            &mut tag,
        )
        .map_err(io::Error::other)?;
        let sealed = [MAGIC, &nonce, &tag, &cipher].concat();
        publish(&path, &sealed)?;
    }
    Ok(result)
}
#[cfg(windows)]
fn transaction<T>(dir:PathBuf, operation:impl FnOnce(&mut Secrets)->io::Result<(T,bool)>) -> io::Result<T> {
    directory(&dir)?;
    let lock=lockfile(dir.join("vault.lock"))?;
    lock.lock()?;
    let path=dir.join("entries");
    let mut store=match super::private_state::read_regular(&path,LIMIT+65_536) {
        Ok(sealed)=>{
            let plain=super::windows_private::protect(&sealed,false)?;
            if plain.len()>LIMIT {return Err(io::Error::other("vault size limit exceeded"));}
            serde_json::from_slice(&plain)?
        }
        Err(error) if error.kind()==io::ErrorKind::NotFound=> Secrets::new(),
        Err(error)=>return Err(error),
    };
    let (result,changed)=operation(&mut store)?;
    if changed {
        let plain=serde_json::to_vec(&store)?;
        if plain.len()>LIMIT {return Err(io::Error::other("vault size limit exceeded"));}
        publish(&path,&super::windows_private::protect(&plain,true)?)?;
    }
    Ok(result)
}

fn validate_entry(name: &str, value: &str) -> io::Result<()> {
    if name.is_empty()
        || name.len() > 1024
        || name.chars().any(char::is_control)
        || value.len() > 65536
    {
        return Err(io::Error::other("invalid credential name or length"));
    }
    Ok(())
}
pub fn rv_merge(dir: PathBuf, entries: RvMap<String, String>) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        transaction(dir, |store| {
            let before = store.len();
            let mut changed = false;
            for (name, value) in entries.entries() {
                validate_entry(name, value)?;
                if store.get(name) != Some(value) {
                    store.insert(name.clone(), value.clone());
                    changed = true;
                }
            }
            Ok(((store.len() - before) as u64, changed))
        })
        .map_err(|e| e.to_string())
    }))
}
pub fn rv_set(dir: PathBuf, name: String, value: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        transaction(dir, |store| {
            validate_entry(&name, &value)?;
            store.insert(name, value);
            Ok(((), true))
        })
        .map_err(|e| e.to_string())
    }))
}
pub fn rv_get(dir: PathBuf, name: String) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || {
        transaction(dir, |store| Ok((store.get(&name).cloned(), false))).map_err(|e| e.to_string())
    }))
}
pub fn rv_names(dir: PathBuf) -> TaskFuture<Result<RvList<String>, String>> {
    Box::pin(worker(move || {
        transaction(dir, |store| {
            Ok((RvList::new(store.keys().cloned().collect()), false))
        })
        .map_err(|e| e.to_string())
    }))
}
pub fn rv_delete(dir: PathBuf, name: String) -> TaskFuture<Result<bool, String>> {
    Box::pin(worker(move || {
        transaction(dir, |store| {
            let removed = store.remove(&name).is_some();
            Ok((removed, removed))
        })
        .map_err(|e| e.to_string())
    }))
}
