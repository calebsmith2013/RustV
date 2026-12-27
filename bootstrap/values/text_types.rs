// SPDX-License-Identifier: GPL-3.0-only
pub type Builder = rv_Builder;
impl Eq for Builder {}

pub type Codepoints = rv_Codepoints;
pub type Lines = rv_Lines;
pub type Lowercase = rv_Lowercase;
pub type Split = rv_Split;
pub type TrimmedLines = rv_TrimmedLines;
pub type Uppercase = rv_Uppercase;
pub type Words = rv_Words;
pub type SplitPair = rv_SplitPair;

impl Eq for SplitPair {}

impl std::fmt::Debug for SplitPair {
    // Include both parts of the text split in diagnostic output.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SplitPair")
            .field("p_first", &self.p_first)
            .field("p_second", &self.p_second)
            .finish()
    }
}

// The SDK and the synchronous Unicode algorithms share the same range.
// Splits, trims and grapheme views keep the original backing allocation.
#[derive(Clone)]
pub struct View {
    backing: std::sync::Arc<String>,
    start: usize,
    end: usize,
}

impl View {
    // Borrow only the UTF-8 region covered by this view.
    pub(crate) fn as_str(&self) -> &str {
        &self.backing[self.start..self.end]
    }

    // Generated code can borrow a stable receiver for these reads.
    #[doc(hidden)]
    #[inline]
    pub fn byte_len(&self) -> u64 {
        (self.end - self.start) as u64
    }

    // Resolve a relative byte index inside this view or return none.
    #[doc(hidden)]
    #[inline]
    pub fn read_byte(&self, index: u64) -> Option<u8> {
        let offset = rv__view_offset(self.start as u64, self.end as u64, index)?;
        Some(self.backing.as_bytes()[offset as usize])
    }

    // Decode a scalar at the requested view-relative byte offset.
    #[doc(hidden)]
    #[inline]
    pub fn read_scalar(&self, offset: u64) -> Option<u32> {
        let input = self.as_str().as_bytes();
        let (point, _) = rv__read_point(input.len() as u64, offset, |i| u64::from(input[i as usize]))?;
        Some(point as u32)
    }
}

impl PartialEq for View {
    // Compare the visible text of the views independently of their backing stores.
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}
impl Eq for View {}
