// SPDX-License-Identifier: GPL-3.0-only
//! Rust consumer bindings. The embedded worker owns Parquet I/O, locks
//! and publication. Index lookups and file revalidation stay local.
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(not(unix))]
use std::time::SystemTime;

include!("shard_api.rs");
shard_records!(serde::Serialize, serde::Deserialize);

// Only file names cross the worker boundary. The caller supplies the
// dataset root as a native path and retains the original file identities.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct IndexPacket {
    exports: Vec<(String, VerifiedShardReference)>,
    stable: Vec<(StableResumeExportKey, VerifiedShardReference)>,
}

pub fn shard_parquet_directory(root: &Path, options: ShardOptions) -> Result<ShardStats, String> {
    crate::worker::call(
        "shard-write",
        &[root],
        serde_json::to_value(options).map_err(|e| e.to_string())?,
    )
}

pub fn retire_repository_rows(
    root: &Path,
    repositories: &[ShardRepositoryKey],
) -> Result<ShardRetireStats, String> {
    if repositories.is_empty() {
        return Ok(ShardRetireStats::default());
    }
    crate::worker::call(
        "shard-retire",
        &[root],
        serde_json::to_value(repositories).map_err(|e| e.to_string())?,
    )
}

pub fn has_loose_parquet_files(root: &Path) -> Result<bool, String> {
    crate::worker::call("shard-loose", &[root], Value::Null)
}

pub fn load_verified_shard_index(root: &Path) -> Result<VerifiedShardIndex, String> {
    let packet: IndexPacket = crate::worker::call("shard-index", &[root], Value::Null)?;
    let base = shard_output_directory(root);
    let restore = |mut entry: VerifiedShardReference| -> Result<VerifiedShardReference, String> {
        if parse_part_index(entry.path.as_os_str()).is_none() {
            return Err("invalid shard file name in worker index".into());
        }
        entry.path = base.join(&entry.path);
        revalidate_reference(&entry)?;
        Ok(entry)
    };
    let mut index = VerifiedShardIndex::default();
    for (fingerprint, entry) in packet.exports {
        let reference = restore(entry)?;
        if index.exports.insert(fingerprint, reference).is_some() {
            return Err("duplicate worker export".into());
        }
    }
    for (key, entry) in packet.stable {
        let reference = restore(entry)?;
        index
            .logical_repositories
            .insert(key.candidate.logical_repository_key());
        index.stable_candidates.insert(key.candidate.clone());
        if index
            .stable_exports
            .insert(key, VerifiedStableReference { reference })
            .is_some()
        {
            return Err("duplicate stable worker export".into());
        }
    }
    Ok(index)
}
