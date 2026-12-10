// Half-open bounds after converting the optional inclusive end.
pub fn slice_bounds(
    len: usize,
    start: u64,
    end: Option<u64>,
    inclusive: bool,
) -> Option<std::ops::Range<usize>> {
    let first = usize::try_from(start).ok()?;
    let last = match (end, inclusive) {
        (Some(index), true) => usize::try_from(index).ok()?.checked_add(1)?,
        (Some(index), false) => usize::try_from(index).ok()?,
        (None, false) => len,
        (None, true) => return None,
    };
    (first <= last && last <= len).then_some(first..last)
}

pub trait RvSlice: Sized {
    const RANGE_ERROR: &'static str;

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self>;

    fn slice(self, start: u64, end: Option<u64>, inclusive: bool) -> Self {
        self.get_range(start, end, inclusive)
            .expect(Self::RANGE_ERROR)
    }
}

impl<T: Clone> RvSlice for RvList<T> {
    const RANGE_ERROR: &'static str = "list range out of bounds";

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        RvList::get_range(self, start, end, inclusive)
    }
}

impl RvSlice for String {
    const RANGE_ERROR: &'static str = "text range out of bounds or off a UTF-8 boundary";

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        let bounds = slice_bounds(self.len(), start, end, inclusive)?;
        if bounds == (0..self.len()) {
            return Some(self);
        }
        self.get(bounds).map(str::to_owned)
    }
}

impl RvSlice for Arc<[u8]> {
    const RANGE_ERROR: &'static str = "byte range out of bounds";

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        let bounds = slice_bounds(self.len(), start, end, inclusive)?;
        if bounds == (0..self.len()) {
            return Some(self);
        }
        Some(Arc::from(&self[bounds]))
    }
}

pub trait RvByteIndex {
    fn element(&self, index: u64) -> u64;
}

impl RvByteIndex for [u8] {
    fn element(&self, index: u64) -> u64 {
        u64::from(self[usize::try_from(index).expect("byte index exceeds platform size")])
    }
}
