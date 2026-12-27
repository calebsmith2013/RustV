// SPDX-License-Identifier: GPL-3.0-only
// Byte split results support equality and diagnostic formatting in both runtimes.
impl Eq for SplitPair {}

impl std::fmt::Debug for SplitPair {
    // Show both halves of a byte split in the diagnostic record.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SplitPair")
            .field("p_first", &self.p_first)
            .field("p_second", &self.p_second)
            .finish()
    }
}
