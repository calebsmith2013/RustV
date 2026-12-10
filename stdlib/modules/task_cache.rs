// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::RvList;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

struct Entries<T> {
    values: BTreeMap<String, T>,
    order: VecDeque<String>,
    capacity: usize,
}
pub struct Cache<T>(Arc<Mutex<Entries<T>>>);
impl<T> Clone for Cache<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
pub async fn rv_cache<T>(capacity: u64) -> Cache<T> {
    Cache(Arc::new(Mutex::new(Entries {
        values: BTreeMap::new(),
        order: VecDeque::new(),
        capacity: usize::try_from(capacity).unwrap_or(usize::MAX),
    })))
}
pub async fn rv_cache_get<T: Clone>(cache: Cache<T>, key: String) -> Option<T> {
    let mut entries = cache.0.lock().unwrap();
    let value = entries.values.get(&key)?.clone();
    entries.order.retain(|existing| existing != &key);
    entries.order.push_back(key);
    Some(value)
}
pub async fn rv_cache_peek<T: Clone>(cache: Cache<T>, key: String) -> Option<T> {
    cache.0.lock().unwrap().values.get(&key).cloned()
}
pub async fn rv_cache_put<T>(cache: Cache<T>, key: String, value: T) {
    let mut entries = cache.0.lock().unwrap();
    if entries.capacity == 0 {
        return;
    }
    if entries.values.insert(key.clone(), value).is_some() {
        entries.order.retain(|existing| existing != &key);
    }
    entries.order.push_back(key);
    if entries.values.len() > entries.capacity {
        if let Some(old) = entries.order.pop_front() {
            entries.values.remove(&old);
        }
    }
}
pub async fn rv_cache_keys<T>(cache: Cache<T>) -> RvList<String> {
    RvList::new(cache.0.lock().unwrap().order.iter().cloned().collect())
}
pub async fn rv_cache_clear<T>(cache: Cache<T>) {
    let mut entries = cache.0.lock().unwrap();
    entries.values.clear();
    entries.order.clear();
}

pub struct Slot<T>(Arc<Mutex<(u64, Option<T>)>>);
impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
#[derive(Clone)]
pub struct ReadSlot<T> {
    pub p_revision: u64,
    pub p_value: Option<T>,
}
pub async fn rv_slot<T>() -> Slot<T> {
    Slot(Arc::new(Mutex::new((0, None))))
}
pub async fn rv_slot_read<T: Clone>(slot: Slot<T>) -> ReadSlot<T> {
    let current = slot.0.lock().unwrap();
    ReadSlot {
        p_revision: current.0,
        p_value: current.1.clone(),
    }
}
pub async fn rv_slot_publish<T>(slot: Slot<T>, expected: u64, value: T) -> bool {
    let mut current = slot.0.lock().unwrap();
    if current.0 != expected {
        return false;
    }
    current.0 = current.0.checked_add(1).expect("slot revision overflow");
    current.1 = Some(value);
    true
}
pub async fn rv_cache_remove<T>(cache: Cache<T>, key: String) {
    let mut entries = cache.0.lock().unwrap();
    entries.values.remove(&key);
    entries.order.retain(|value| value != &key);
}
