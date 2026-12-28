// SPDX-License-Identifier: GPL-3.0-only
// Shared shard options, statistics and verified file identities.
// Upstream Gitbox ac2fcf9f41c2f60adf087f3b9fd7b3af67173faf, src/parquet_shard.rs.
pub const DEFAULT_TARGET_BYTES: u64 = 512 * 1024 * 1024;

const SHARDS_DIRECTORY: &str = "parquet-shards";
const PART_PREFIX: &str = "part-";
const PART_SUFFIX: &str = ".parquet";

// The standalone Rust client derives its own codecs for these records.
// The SDK worker reads and writes the pipe with metadata.rv.
macro_rules! shard_records {
    ($($extra:path),*) => {
        #[derive($($extra,)* Debug, Clone, Copy)]
        pub struct ShardOptions {
            /// Approximate target based on the sum of the compressed per-repository inputs.
            pub target_bytes: u64,
            /// Remove per-repository Parquet files after their part is durably verified.
            pub remove_inputs: bool,
        }

        #[derive($($extra,)* Debug, Default, Clone, PartialEq, Eq)]
        pub struct ShardStats {
            pub shards_written: usize,
            pub rows_written: usize,
            pub existing_shards: usize,
            pub existing_rows: usize,
            pub existing_bytes: u64,
            pub duplicate_inputs: usize,
            pub input_files_removed: usize,
            /// Older physical repository rows removed from the active shard dataset.
            pub rows_superseded: usize,
            /// Existing parts copied forward because one or more rows were superseded.
            pub parts_rewritten: usize,
            /// Bytes in parts written by this call, excluding existing immutable parts.
            pub output_bytes: u64,
        }

        /// Stable repository identity used to retire previously packed training rows
        /// after a later revision is intentionally filtered out.
        #[derive($($extra,)* Debug, Clone, PartialEq, Eq, Hash)]
        pub struct ShardRepositoryKey {
            pub source: String,
            pub provider: String,
            pub source_name: String,
            pub repo_path: String,
        }

        #[derive($($extra,)* Debug, Default, Clone, PartialEq, Eq)]
        pub struct ShardRetireStats {
            pub rows_superseded: usize,
            pub parts_rewritten: usize,
            pub shards_written: usize,
            pub output_bytes: u64,
        }

        #[derive($($extra,)* Debug, Clone)]
        struct VerifiedShardReference {
            path: PathBuf,
            part_identity: PathIdentity,
            sidecar_identity: PathIdentity,
        }

        #[derive($($extra,)* Debug, Clone, PartialEq, Eq, Hash)]
        struct StableResumeCandidateKey {
            source: String,
            provider: String,
            source_name: String,
            repo_path: String,
            profile: String,
        }

        #[derive($($extra,)* Debug, Clone, PartialEq, Eq, Hash)]
        struct StableResumeExportKey {
            candidate: StableResumeCandidateKey,
            commit_id: String,
        }

        #[derive($($extra,)* Debug, Clone, PartialEq, Eq)]
        pub struct PathIdentity {
            size: u64,
            #[cfg(unix)]
            device: u64,
            #[cfg(unix)]
            inode: u64,
            #[cfg(unix)]
            modified_seconds: i64,
            #[cfg(unix)]
            modified_nanoseconds: i64,
            #[cfg(unix)]
            changed_seconds: i64,
            #[cfg(unix)]
            changed_nanoseconds: i64,
            #[cfg(not(unix))]
            modified: Option<SystemTime>,
        }
    };
}

impl Default for ShardOptions {
    fn default() -> Self {
        Self {
            target_bytes: DEFAULT_TARGET_BYTES,
            remove_inputs: true,
        }
    }
}

/// A checksum-verified lookup of exports already packed into immutable shards.
/// Load this once per sync; lookups are then constant-time and do not rehash a
/// 512 MiB part for every repository.
#[derive(Debug, Default)]
pub struct VerifiedShardIndex {
    exports: HashMap<String, VerifiedShardReference>,
    #[allow(dead_code)]
    logical_repositories: HashSet<LogicalRepositoryKey>,
    stable_candidates: HashSet<StableResumeCandidateKey>,
    stable_exports: HashMap<StableResumeExportKey, VerifiedStableReference>,
}

impl VerifiedShardIndex {
    pub fn shard_for_export(&self, export_fingerprint: &str) -> Option<&Path> {
        self.exports
            .get(export_fingerprint)
            .map(|entry| entry.path.as_path())
    }

    /// Revalidates the cheap filesystem identity captured during the initial
    /// checksum pass. This detects replacement and in-place mutation before a
    /// packed export is used to authorize checkout deletion without rehashing a
    /// 512 MiB part once for every repository row.
    pub fn revalidate_export(&self, export_fingerprint: &str) -> Result<Option<&Path>, String> {
        let Some(entry) = self.exports.get(export_fingerprint) else {
            return Ok(None);
        };
        revalidate_reference(entry).map(Some)
    }

    /// Returns whether a verified shard contains a metadata-independent
    /// candidate for this source, repository, and export profile. This is only
    /// a pre-probe hint; callers must resolve the remote commit and finish with
    /// [`Self::revalidate_stable_export`] before reusing the record.
    pub fn has_stable_export_candidate(
        &self,
        source: &str,
        provider: &str,
        source_name: &str,
        repo_path: &str,
        profile: &str,
    ) -> bool {
        stable_resume_candidate_key(source, provider, source_name, repo_path, profile)
            .is_some_and(|key| self.stable_candidates.contains(&key))
    }

    /// Returns whether this verified index snapshot contains any active row for
    /// the logical repository, independent of its commit and export profile.
    /// Reload the index after a successful [`retire_repository_rows`] call;
    /// previously loaded indexes intentionally remain immutable snapshots.
    #[allow(dead_code)]
    pub fn has_logical_repository(
        &self,
        source: &str,
        provider: &str,
        source_name: &str,
        repo_path: &str,
    ) -> bool {
        stable_resume_candidate_key(source, provider, source_name, repo_path, "source-v1")
            .is_some_and(|candidate| {
                self.logical_repositories
                    .contains(&candidate.logical_repository_key())
            })
    }

    /// Finds an export by immutable snapshot identity while deliberately
    /// ignoring mutable provider API metadata. The selected shard and checksum
    /// sidecar are revalidated before the path is returned. When the same
    /// snapshot was exported with multiple metadata revisions, the record from
    /// the highest-numbered verified shard is selected deterministically.
    pub fn revalidate_stable_export(
        &self,
        source: &str,
        provider: &str,
        source_name: &str,
        repo_path: &str,
        profile: &str,
        commit_id: &str,
    ) -> Result<Option<&Path>, String> {
        let Some(candidate) =
            stable_resume_candidate_key(source, provider, source_name, repo_path, profile)
        else {
            return Ok(None);
        };
        if !valid_sha1_hex(commit_id) {
            return Ok(None);
        }
        let key = StableResumeExportKey {
            candidate,
            commit_id: commit_id.to_ascii_lowercase(),
        };
        let Some(entry) = self.stable_exports.get(&key) else {
            return Ok(None);
        };
        revalidate_reference(&entry.reference).map(Some)
    }

    pub fn len(&self) -> usize {
        self.exports.len()
    }

    pub fn is_empty(&self) -> bool {
        self.exports.is_empty()
    }
}

fn revalidate_reference(entry: &VerifiedShardReference) -> Result<&Path, String> {
    if path_identity(&entry.path, "Parquet shard")? != entry.part_identity {
        return Err(format!(
            "Parquet shard {} changed after its checksum was verified",
            entry.path.display()
        ));
    }
    let sidecar = part_sidecar_path(&entry.path);
    if path_identity(&sidecar, "Parquet shard manifest")? != entry.sidecar_identity {
        return Err(format!(
            "Parquet shard manifest {} changed after its checksum was verified",
            sidecar.display()
        ));
    }
    Ok(entry.path.as_path())
}

#[derive(Debug, Clone)]
struct VerifiedStableReference {
    reference: VerifiedShardReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LogicalRepositoryKey {
    source: String,
    provider: String,
    source_name: String,
    repo_path: String,
}

impl StableResumeCandidateKey {
    fn logical_repository_key(&self) -> LogicalRepositoryKey {
        LogicalRepositoryKey {
            source: self.source.clone(),
            provider: self.provider.clone(),
            source_name: self.source_name.clone(),
            repo_path: self.repo_path.clone(),
        }
    }
}

impl PathIdentity {
    pub fn size(&self) -> u64 {
        self.size
    }

    fn same_file_object(&self, other: &Self) -> bool {
        if self.size != other.size {
            return false;
        }
        #[cfg(unix)]
        {
            self.device == other.device && self.inode == other.inode
        }
        #[cfg(not(unix))]
        {
            true
        }
    }
}

pub fn shard_output_directory(parquet_root: &Path) -> PathBuf {
    parquet_root.with_file_name(SHARDS_DIRECTORY)
}

fn valid_extraction_filter_profile(profile: &str) -> bool {
    if matches!(
        profile,
        "code-binary-synopsis-v1" | "text-binary-synopsis-v1"
    ) {
        return true;
    }

    valid_document_filter_profile(profile)
        || valid_document_capability_profile(
            profile,
            &["code-documents-binary-v1-", "text-documents-binary-v1-"],
        )
}

fn valid_stable_export_profile(profile: &str) -> bool {
    let base = research_profile_parts(profile).map_or(profile, |(base, _)| base);
    matches!(base, "code-only-v1" | "source-v1") || valid_extraction_filter_profile(base)
}

fn research_profile_parts(profile: &str) -> Option<(&str, &str)> {
    let (base, digest) = profile.rsplit_once("-research-v1-")?;
    (!base.is_empty() && digest.len() == 12 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then_some((base, digest))
}

fn valid_sha1_hex(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn stable_resume_candidate_key(
    source: &str,
    provider: &str,
    source_name: &str,
    repo_path: &str,
    profile: &str,
) -> Option<StableResumeCandidateKey> {
    let relative_repo_path = Path::new(repo_path);
    if source.is_empty()
        || provider.is_empty()
        || source_name.is_empty()
        || relative_repo_path.components().next().is_none()
        || relative_repo_path
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
        || !valid_stable_export_profile(profile)
    {
        return None;
    }
    Some(StableResumeCandidateKey {
        source: source.to_string(),
        provider: provider.to_string(),
        source_name: source_name.to_string(),
        repo_path: repo_path.to_string(),
        profile: profile.to_string(),
    })
}

fn valid_document_filter_profile(profile: &str) -> bool {
    valid_document_capability_profile(profile, &["code-documents-v1-", "text-documents-v1-"])
}

fn valid_document_capability_profile(profile: &str, prefixes: &[&str]) -> bool {
    const CAPABILITY_SUFFIXES: &[&str] = &[
        "none",
        "pdf",
        "office",
        "ebook",
        "pdf-office",
        "pdf-ebook",
        "office-ebook",
        "pdf-office-ebook",
    ];
    prefixes
        .iter()
        .find_map(|prefix| profile.strip_prefix(prefix))
        .is_some_and(|suffix| {
            CAPABILITY_SUFFIXES.contains(&suffix)
                || suffix
                    .rsplit_once('-')
                    .is_some_and(|(capabilities, digest)| {
                        CAPABILITY_SUFFIXES.contains(&capabilities)
                            && capabilities != "none"
                            && digest.len() == 12
                            && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                    })
        })
}

pub(super) fn path_identity(path: &Path, description: &str) -> Result<PathIdentity, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|err| format!("cannot inspect {description} {}: {err}", path.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "{description} {} is not a regular file",
            path.display()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(PathIdentity {
            size: metadata.len(),
            device: metadata.dev(),
            inode: metadata.ino(),
            modified_seconds: metadata.mtime(),
            modified_nanoseconds: metadata.mtime_nsec(),
            changed_seconds: metadata.ctime(),
            changed_nanoseconds: metadata.ctime_nsec(),
        })
    }
    #[cfg(not(unix))]
    {
        Ok(PathIdentity {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

fn parse_part_index(name: &OsStr) -> Option<u64> {
    let name = name.to_str()?;
    let digits = name.strip_prefix(PART_PREFIX)?.strip_suffix(PART_SUFFIX)?;
    (digits.len() >= 5 && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

fn input_sidecar_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(".manifest.json");
    path.with_file_name(name)
}

fn part_sidecar_path(path: &Path) -> PathBuf {
    input_sidecar_path(path)
}
