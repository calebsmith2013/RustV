// SPDX-License-Identifier: GPL-3.0-only
//! The public Gitbox Rust API, backed by the RustV application and its SDK.
pub mod archive;
pub mod parquet_export;
mod receipt_json;
#[path = "filter_receipt.rs"]
mod receipts;
pub mod research;
mod research_policy;
#[allow(dead_code)]
mod shards;
mod worker;

// Keep the standalone client usable without an installed compiler.
// The SDK checks this translation against the RustV digest sources.
mod digests;
use digests::rustv as hashes;
struct Sha1(hashes::rv__Sha1);

// The independent client uses its existing platform constants. The shared
// reader checks the opened descriptor and file identity before reading.
#[cfg(unix)]
fn sample_receipt(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::File::options().read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)
}

// Keep the adapter tests independent of the RustV temporary directory kit.
#[cfg(all(test, target_os = "linux"))]
fn receipt_sandbox() -> std::io::Result<tempfile::TempDir> {
    tempfile::tempdir()
}

// Return the expected nonblocking bit for the Linux descriptor check.
#[cfg(all(test, target_os = "linux"))]
fn receipt_nonblock() -> i32 { libc::O_NONBLOCK }

impl Sha1 {
    // Initialize a digest for a compatibility receipt.
    fn new() -> Self {
        Self(hashes::rv__sha1_start())
    }
    // Hash the next canonical receipt fragment.
    fn update(&mut self, data: impl AsRef<[u8]>) {
        let chunk = data.as_ref();
        self.0 = hashes::rv__sha1_feed(self.0.clone(), chunk.len() as u64, |i| chunk[i as usize].into());
    }
    // Render the canonical lowercase receipt digest.
    fn finish(self) -> String {
        hashes::rv__sha1_hex(self.0)
    }
}

#[cfg(test)]
mod digest_tests {
    use super::Sha1;

    #[test]
    fn fragmented_receipt() {
        let mut hash = Sha1::new();
        hash.update(b"a");
        hash.update(b"");
        hash.update(b"bc");
        assert_eq!(hash.finish(), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}

pub mod filter_receipt {
    pub use crate::receipts::{
        FILTERED_RECEIPT_SCHEMA_VERSION, FilteredFinding, FilteredOutcome, FilteredReceipt,
        FilteredReceiptIdentity, load_verified_filtered_receipt, read_filtered_receipt,
        write_filtered_receipt_create_new, write_filtered_receipt_replace,
    };
}
pub mod parquet_shard {
    pub use crate::shards::{
        DEFAULT_TARGET_BYTES, ShardOptions, ShardRepositoryKey, ShardRetireStats, ShardStats,
        VerifiedShardIndex, has_loose_parquet_files, load_verified_shard_index,
        retire_repository_rows, shard_output_directory, shard_parquet_directory,
    };
}
/// Invoke the installed worker and propagate its exit status.
pub fn cli_main() -> std::process::ExitCode {
    match worker::cli() {
        Ok(code) => code.into(),
        Err(error) => {
            eprintln!("gitbox: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
