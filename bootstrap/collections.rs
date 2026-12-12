#[cfg_attr(
    feature = "shared-runtime",
    derive(serde::Serialize, serde::Deserialize)
)]
#[derive(Clone, PartialEq, Eq)]
pub struct RvList<T>(Arc<Vec<T>>);

impl<T> RvList<T> {
    pub fn from_vec(values: Vec<T>) -> Self {
        Self(Arc::new(values))
    }
}

impl<T: Clone> RvList<T> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn new(values: Vec<T>) -> Self {
        Self(Arc::new(values))
    }

    pub fn element(&self, index: u64) -> T {
        let i = usize::try_from(index).expect("list index exceeds platform size");
        self.0.get(i).expect("list index out of bounds").clone()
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

pub async fn rv_list_last<T: Clone>(values: RvList<T>) -> Option<T> {
    values.0.last().cloned()
}

pub async fn rv_list_contains<T: PartialEq>(values: RvList<T>, value: T) -> bool {
    values.0.contains(&value)
}

pub async fn rv_list_get<T: Clone>(values: RvList<T>, index: u64) -> Option<T> {
    usize::try_from(index)
        .ok()
        .and_then(|i| values.0.get(i))
        .cloned()
}

pub async fn rv_list_get_range<T: Clone>(
    values: RvList<T>, start: u64, end: Option<u64>, inclusive: bool,
) -> Option<RvList<T>> {
    values.get_range(start, end, inclusive)
}
