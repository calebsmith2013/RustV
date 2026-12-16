impl<T> RvList<T> {
    pub fn from_vec(values: Vec<T>) -> Self {
        Self(Arc::new(values))
    }

    /// Borrow a snapshot for read-only SDK algorithms. Comparing a key
    /// should not require cloning it or its enclosing list.
    pub fn as_slice(&self) -> &[T] {
        self.0.as_slice()
    }
}

impl<T: Clone> RvList<T> {
    /// Recover the host vector. A uniquely owned result reuses its allocation.
    pub fn into_vec(self) -> Vec<T> {
        Arc::unwrap_or_clone(self.0)
    }

    pub fn repeat(value: T, count: u64) -> Self {
        let length = usize::try_from(count).expect("list length exceeds platform size");
        Self::new(vec![value; length])
    }

    /// Validate before copying a shared snapshot. Nested writes copy only
    /// the lists on the path to the selected value.
    pub fn element_mut(&mut self, index: u64) -> &mut T {
        let i = self.edit_index(index, false);
        &mut Arc::make_mut(&mut self.0)[i]
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn new(values: Vec<T>) -> Self {
        Self(Arc::new(values))
    }

    #[inline]
    pub fn element_ref(&self, index: u64) -> &T {
        Self::slice_ref(&self.0, index)
    }

    /// Use the same checked lookup before and after sharing the list.
    #[inline]
    pub fn slice_ref(values: &[T], index: u64) -> &T {
        let i = usize::try_from(index).expect("list index exceeds platform size");
        values.get(i).expect("list index out of bounds")
    }

    pub fn element(&self, index: u64) -> T {
        self.element_ref(index).clone()
    }

    pub fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        let bounds = slice_bounds(self.0.len(), start, end, inclusive)?;
        if bounds == (0..self.0.len()) {
            return Some(self);
        }
        Some(Self::from_vec(self.0[bounds].to_vec()))
    }

    pub fn append(&mut self, value: T) {
        Arc::make_mut(&mut self.0).push(value);
    }

    pub fn extend_list(&mut self, source: Self) {
        if source.0.is_empty() {
            return;
        }
        if self.0.is_empty() {
            *self = source;
            return;
        }
        let destination = Arc::make_mut(&mut self.0);
        match Arc::try_unwrap(source.0) {
            Ok(items) => destination.extend(items),
            Err(items) => destination.extend_from_slice(&items),
        }
    }

    pub fn truncate(&mut self, length: u64) {
        let Ok(length) = usize::try_from(length) else {
            return;
        };
        if length >= self.0.len() {
            return;
        }
        if let Some(items) = Arc::get_mut(&mut self.0) {
            items.truncate(length);
        } else {
            self.0 = Arc::new(self.0[..length].to_vec());
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.0.is_empty() {
            return None;
        }
        Arc::make_mut(&mut self.0).pop()
    }

    fn edit_index(&self, index: u64, allow_end: bool) -> usize {
        let i = usize::try_from(index).expect("list index exceeds platform size");
        assert!(
            i < self.len() || (allow_end && i == self.len()),
            "list index out of bounds"
        );
        i
    }

    pub fn insert_at(&mut self, index: u64, value: T) {
        let i = self.edit_index(index, true);
        Arc::make_mut(&mut self.0).insert(i, value);
    }

    pub fn remove_at(&mut self, index: u64) -> T {
        let i = self.edit_index(index, false);
        Arc::make_mut(&mut self.0).remove(i)
    }

    pub fn swap(&mut self, first: u64, second: u64) {
        let first = self.edit_index(first, false);
        let second = self.edit_index(second, false);
        if first != second {
            Arc::make_mut(&mut self.0).swap(first, second);
        }
    }

    pub fn reverse(&mut self) {
        if self.len() > 1 {
            Arc::make_mut(&mut self.0).reverse();
        }
    }

    pub fn swap_remove(&mut self, index: u64) -> T {
        let i = self.edit_index(index, false);
        Arc::make_mut(&mut self.0).swap_remove(i)
    }

    pub fn split_off(&mut self, index: u64) -> Self {
        let i = self.edit_index(index, true);
        if i == self.len() {
            return Self::new(Vec::new());
        }
        if i == 0 {
            return std::mem::replace(self, Self::new(Vec::new()));
        }
        if let Some(items) = Arc::get_mut(&mut self.0) {
            return Self::new(items.split_off(i));
        }
        let tail = Self::new(self.0[i..].to_vec());
        self.0 = Arc::new(self.0[..i].to_vec());
        tail
    }

    pub fn replace_at(&mut self, index: u64, value: T) -> Option<T> {
        let i = usize::try_from(index).ok()?;
        if i >= self.0.len() {
            return None;
        }
        Some(std::mem::replace(&mut Arc::make_mut(&mut self.0)[i], value))
    }

    pub fn elements(&self) -> impl Iterator<Item = T> + '_ {
        self.0.iter().cloned()
    }
}

impl<T: Clone + PartialEq> RvList<T> {
    pub fn dedup(&mut self) {
        if let Some(items) = Arc::get_mut(&mut self.0) {
            items.dedup();
            return;
        }
        // Keep shared storage until the first duplicate. Copy only run leaders.
        let Some(first) = self.0.windows(2).position(|pair| pair[1] == pair[0]) else {
            return;
        };
        let mut kept = self.0[..=first].to_vec();
        for item in &self.0[first + 2..] {
            if Some(item) != kept.last() {
                kept.push(item.clone());
            }
        }
        self.0 = Arc::new(kept);
    }
}

pub trait RvSequence {
    type Item;

    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_;

    fn pairs(&self) -> impl Iterator<Item = (u64, Self::Item)> + '_ {
        (0u64..).zip(self.elements())
    }
}

impl<T: Clone> RvSequence for RvList<T> {
    type Item = T;

    fn elements(&self) -> impl Iterator<Item = T> + '_ {
        RvList::elements(self)
    }
}

impl RvSequence for [u8] {
    type Item = u64;

    fn elements(&self) -> impl Iterator<Item = u64> + '_ {
        self.iter().copied().map(u64::from)
    }
}

impl RvSequence for str {
    type Item = String;

    fn elements(&self) -> impl Iterator<Item = String> + '_ {
        self.chars().map(|ch| ch.to_string())
    }

    fn pairs(&self) -> impl Iterator<Item = (u64, String)> + '_ {
        self.char_indices().map(|(byte, ch)| (byte as u64, ch.to_string()))
    }
}

pub async fn rv_list_len<T>(values: RvList<T>) -> u64 {
    values.0.len() as u64
}

pub async fn rv_list_first<T: Clone>(values: RvList<T>) -> Option<T> {
    RvRead::rv_list_first(&values)
}

impl RvRead {
    #[inline]
    pub fn rv_list_first<T: Clone>(values: &RvList<T>) -> Option<T> {
        values.0.first().cloned()
    }
}

pub async fn rv_list_last<T: Clone>(values: RvList<T>) -> Option<T> {
    RvRead::rv_list_last(&values)
}

impl RvRead {
    #[inline]
    pub fn rv_list_last<T: Clone>(values: &RvList<T>) -> Option<T> {
        values.0.last().cloned()
    }
}

pub async fn rv_list_contains<T: PartialEq>(values: RvList<T>, value: T) -> bool {
    RvRead::rv_list_contains(&values, &value)
}

impl RvRead {
    #[inline]
    pub fn rv_list_contains<T: PartialEq>(values: &RvList<T>, value: &T) -> bool {
        values.0.contains(value)
    }
}

pub async fn rv_list_get<T: Clone>(values: RvList<T>, index: u64) -> Option<T> {
    RvRead::rv_list_get(&values, index)
}

impl RvRead {
    #[inline]
    pub fn rv_list_get<T: Clone>(values: &RvList<T>, index: u64) -> Option<T> {
        usize::try_from(index)
            .ok()
            .and_then(|i| values.0.get(i))
            .cloned()
    }
}

pub async fn rv_list_get_range<T: Clone>(
    values: RvList<T>, start: u64, end: Option<u64>, inclusive: bool,
) -> Option<RvList<T>> {
    values.get_range(start, end, inclusive)
}

// Fixed arrays own their slots inline. The length is part of the type and
// never has to be loaded from shared or dynamically allocated storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RvArray<T, const N: usize>(pub [T; N]);

impl<T, const N: usize> RvArray<T, N> {
    pub fn element_mut(&mut self, index: u64) -> &mut T {
        let i = usize::try_from(index).expect("array index exceeds platform size");
        self.0.get_mut(i).expect("array index out of bounds")
    }
}

impl<T: Clone, const N: usize> RvArray<T, N> {
    pub fn repeat(value: T) -> Self {
        Self(std::array::from_fn(|_| value.clone()))
    }

    pub fn element(&self, index: u64) -> T {
        let i = usize::try_from(index).expect("array index exceeds platform size");
        self.0.get(i).expect("array index out of bounds").clone()
    }
}

impl<T: Clone, const N: usize> RvSequence for RvArray<T, N> {
    type Item = T;

    fn elements(&self) -> impl Iterator<Item = T> + '_ {
        self.0.iter().cloned()
    }
}

impl<T, const N: usize> RvWriteIndex for RvArray<T, N> {
    type Element = T;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut T)) {
        edit(self.element_mut(index));
    }
}

pub async fn rv_array_len<T, const N: usize>(values: RvArray<T, N>) -> u64 {
    values.0.len() as u64
}

pub async fn rv_array_get<T: Clone, const N: usize>(values: RvArray<T, N>, index: u64) -> Option<T> {
    values.0.get(usize::try_from(index).ok()?).cloned()
}

pub async fn rv_array_to_list<T, const N: usize>(values: RvArray<T, N>) -> RvList<T> {
    RvList::from_vec(Vec::from(values.0))
}
