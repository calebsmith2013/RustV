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

// Byte expressions use int. Widen one slot for compound arithmetic and
// narrow only the final result, after evaluating the right side once.
pub trait RvWriteIndex {
    type Element;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut Self::Element));
}

impl<T: Clone> RvWriteIndex for RvList<T> {
    type Element = T;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut T)) {
        edit(self.element_mut(index));
    }
}

impl RvWriteIndex for Arc<[u8]> {
    type Element = u64;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut u64)) {
        let i = usize::try_from(index).expect("byte index exceeds platform size");
        let mut value = u64::from(*self.get(i).expect("byte index out of bounds"));
        edit(&mut value);
        let next = u8::try_from(value).expect("byte value outside 0..=255");
        if next != self[i] {
            Arc::make_mut(self)[i] = next;
        }
    }
}

pub fn try_replace_byte(data: &mut Arc<[u8]>, index: u64, value: u64) -> Option<u64> {
    let i = usize::try_from(index).ok()?;
    let next = u8::try_from(value).ok()?;
    let old = *data.get(i)?;
    if old != next {
        Arc::make_mut(data)[i] = next;
    }
    Some(u64::from(old))
}

pub fn try_push_codepoint(text: &mut String, value: u64) -> bool {
    let Some(ch) = u32::try_from(value).ok().and_then(char::from_u32) else {
        return false;
    };
    text.push(ch);
    true
}
