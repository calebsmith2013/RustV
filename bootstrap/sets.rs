// SPDX-License-Identifier: GPL-3.0-only
// Copies and active iterators keep their original tree. A no-op edit on
// shared storage should not copy the whole tree just to report false.
impl<T: Ord> RvSet<T> {
    pub fn new() -> Self {
        Self(Arc::default())
    }

    pub fn clear(&mut self) {
        if !self.0.is_empty() {
            *self = Self::new();
        }
    }
}

impl<T: Ord + Clone> RvSet<T> {
    pub fn insert(&mut self, value: T) -> bool {
        if let Some(items) = Arc::get_mut(&mut self.0) {
            return items.insert(value);
        }
        !self.0.contains(&value) && Arc::make_mut(&mut self.0).insert(value)
    }

    pub fn remove(&mut self, value: T) -> bool {
        if let Some(items) = Arc::get_mut(&mut self.0) {
            return items.remove(&value);
        }
        self.0.contains(&value) && Arc::make_mut(&mut self.0).remove(&value)
    }
}

impl<T: Ord + Clone> RvSequence for RvSet<T> {
    type Item = T;

    fn elements(&self) -> impl Iterator<Item = T> + '_ {
        self.0.iter().cloned()
    }
}

pub async fn rv_set_from<T: Ord + Clone>(items: RvList<T>) -> RvSet<T> {
    RvSet(Arc::new(
        Arc::unwrap_or_clone(items.0).into_iter().collect(),
    ))
}

pub async fn rv_set_values<T: Ord + Clone>(items: RvSet<T>) -> RvList<T> {
    let values = match Arc::try_unwrap(items.0) {
        Ok(tree) => tree.into_iter().collect(),
        Err(tree) => tree.iter().cloned().collect(),
    };
    RvList::new(values)
}

pub async fn rv_set_len<T: Ord>(items: RvSet<T>) -> u64 {
    RvRead::rv_set_len(&items)
}

impl RvRead {
    #[inline]
    pub fn rv_set_len<T: Ord>(items: &RvSet<T>) -> u64 {
        items.0.len() as u64
    }
}

pub async fn rv_set_contains<T: Ord>(items: RvSet<T>, value: T) -> bool {
    RvRead::rv_set_contains(&items, &value)
}

impl RvRead {
    #[inline]
    pub fn rv_set_contains<T: Ord>(items: &RvSet<T>, value: &T) -> bool {
        items.0.contains(value)
    }
}

pub async fn rv_set_is_subset<T: Ord>(items: RvSet<T>, other: RvSet<T>) -> bool {
    items.0.is_subset(&other.0)
}

pub async fn rv_set_is_disjoint<T: Ord>(left: RvSet<T>, right: RvSet<T>) -> bool {
    left.0.is_disjoint(&right.0)
}

pub async fn rv_set_union<T: Ord + Clone>(left: RvSet<T>, right: RvSet<T>) -> RvSet<T> {
    if left.0.is_empty() {
        return right;
    }
    if right.0.is_empty() || Arc::ptr_eq(&left.0, &right.0) {
        return left;
    }
    RvSet(Arc::new(&*left.0 | &*right.0))
}

pub async fn rv_set_intersection<T: Ord + Clone>(left: RvSet<T>, right: RvSet<T>) -> RvSet<T> {
    if left.0.is_empty() || Arc::ptr_eq(&left.0, &right.0) {
        return left;
    }
    if right.0.is_empty() {
        return right;
    }
    RvSet(Arc::new(&*left.0 & &*right.0))
}

pub async fn rv_set_difference<T: Ord + Clone>(left: RvSet<T>, right: RvSet<T>) -> RvSet<T> {
    if left.0.is_empty() || right.0.is_empty() {
        return left;
    }
    if Arc::ptr_eq(&left.0, &right.0) {
        return RvSet::new();
    }
    RvSet(Arc::new(&*left.0 - &*right.0))
}

pub async fn rv_set_symmetric_difference<T: Ord + Clone>(
    left: RvSet<T>,
    right: RvSet<T>,
) -> RvSet<T> {
    if left.0.is_empty() {
        return right;
    }
    if right.0.is_empty() {
        return left;
    }
    if Arc::ptr_eq(&left.0, &right.0) {
        return RvSet::new();
    }
    RvSet(Arc::new(&*left.0 ^ &*right.0))
}
