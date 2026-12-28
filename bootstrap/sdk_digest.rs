// SPDX-License-Identifier: GPL-3.0-only
//! The portable seed must build before any RustV source is available.
//! Later stages use the SDK implementation for locks, reuse and components.
#[cfg(rv_scanner)]
mod digests {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/digests.rs"));
}
#[cfg(rv_scanner)]
use digests::rustv as hashes;
#[cfg(rv_scanner)]
// Only the portable kit needs both the hexadecimal and binary forms.
#[cfg_attr(not(portable_sdk), allow(dead_code))]
mod stream {
    // The source-tree compiler must still build before rustv-import. Use the
    // checked lowering of the stream adapter, just as the importer does.
    #[cfg(not(any(portable_sdk, bundled_driver)))]
    include!("values/host_sha256_stream.rs");
    #[cfg(any(portable_sdk, bundled_driver))]
    include!(concat!(env!("RUSTV_CORE_DIR"), "/host_sha256_stream.rs"));
}

#[cfg(not(rv_scanner))]
mod stream {
    use sha2::Digest;
    use std::io;

    #[derive(Clone, Default)]
    pub struct Sha256(sha2::Sha256);

    impl Sha256 {
        pub fn new() -> Self {
            Self::default()
        }
        pub fn update(&mut self, data: impl AsRef<[u8]>) {
            self.0.update(data);
        }
        pub fn finish(self) -> String {
            format!("{:x}", self.0.finalize())
        }
        pub fn into_bytes(self) -> [u8; 32] {
            self.0.finalize().into()
        }
    }

    impl io::Write for Sha256 {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.0.write(data)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }
}

pub(crate) use stream::Sha256;
