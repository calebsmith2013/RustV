// SPDX-License-Identifier: GPL-3.0-only
// Borrow the file reader's chunks for the generated SHA-256 implementation.
use super::hashes;
use std::io;

#[derive(Clone)]
pub struct Sha256(hashes::rv__Sha256);

impl Default for Sha256 {
    // Initialize an empty SHA-256 digest state.
    fn default() -> Self {
        Self(hashes::rv__sha256_start())
    }
}

impl Sha256 {
    // Start a fresh SHA-256 stream.
    pub fn new() -> Self {
        Self::default()
    }

    // Feed the byte slice to the shared RustV SHA-256 implementation.
    pub fn update(&mut self, data: impl AsRef<[u8]>) {
        let chunk = data.as_ref();
        self.0 = hashes::rv__sha256_feed(self.0.clone(), chunk.len() as u64, |i| {
            chunk[i as usize].into()
        });
    }

    // Complete the stream and return the hexadecimal SHA-256 digest.
    pub fn finish(self) -> String {
        hashes::rv__sha256_hex(self.0)
    }

    // Complete the stream and return the digest as bytes.
    pub fn into_bytes(self) -> [u8; 32] {
        hashes::rv__sha256_bytes(self.0).0
    }
}

impl io::Write for Sha256 {
    // Consume the entire input buffer and report its byte length.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.update(buf);
        Ok(buf.len())
    }
    // Succeed immediately because the stream has no deferred writes.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
