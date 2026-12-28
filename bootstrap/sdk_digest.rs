// SPDX-License-Identifier: GPL-3.0-only
//! All installed drivers use RustV for lockfiles, reuse and component receipts.
mod digests {
    #[cfg(rv_scanner)]
    include!(concat!(env!("RUSTV_CORE_DIR"), "/digests.rs"));
    #[cfg(not(rv_scanner))]
    include!(concat!(env!("RUSTV_CORE_DIR"), "/seed_digests.rs"));
}
use digests::rustv as hashes;

// Only the portable kit needs both the hexadecimal and binary forms.
#[cfg_attr(not(portable_sdk), allow(dead_code))]
mod stream {
    // Both seeds precede rustv-import. Use the checked lowering of the
    // stream adapter until the generated adapter is available.
    #[cfg(not(all(rv_scanner, any(portable_sdk, bundled_driver))))]
    include!("values/host_sha256_stream.rs");
    #[cfg(all(rv_scanner, any(portable_sdk, bundled_driver)))]
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_sha256_stream.rs"));
}

pub(crate) use stream::Sha256;
