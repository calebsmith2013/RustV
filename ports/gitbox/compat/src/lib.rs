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

// The standalone Rust adapter can run with just a prebuilt worker and no
// RustV SDK. Shared storage code uses the SDK digest in RustV packages.
use sha1::Digest;
struct Sha1(sha1::Sha1);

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
        Self(sha1::Sha1::new())
    }
    // Hash the next canonical receipt fragment.
    fn update(&mut self, data: impl AsRef<[u8]>) {
        self.0.update(data)
    }
    fn finish(self) -> String {
        format!("{:x}", self.0.finalize())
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
