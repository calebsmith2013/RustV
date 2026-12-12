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

#[cfg_attr(feature = "shared-runtime", derive(serde::Serialize))]
#[derive(Clone, PartialEq, Eq)]
pub struct RvMap<K: Ord, V>(Arc<std::collections::BTreeMap<K, V>>);

// JSON data producers can use either an object or a sequence of typed key/value
// pairs, especially for sparse vectors with numeric keys. Decode both directly
// into the shared map without allocating an intermediate JSON document.
#[cfg(feature = "shared-runtime")]
impl<'de, K: Ord + serde::Deserialize<'de>, V: serde::Deserialize<'de>> serde::Deserialize<'de>
    for RvMap<K, V>
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapVisitor<K, V>(std::marker::PhantomData<(K, V)>);
        impl<'de, K: Ord + serde::Deserialize<'de>, V: serde::Deserialize<'de>> serde::de::Visitor<'de>
            for MapVisitor<K, V>
        {
            type Value = RvMap<K, V>;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a map or a sequence of key/value pairs")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut items = std::collections::BTreeMap::new();
                while let Some((key, value)) = access.next_entry()? {items.insert(key, value);}
                Ok(RvMap(Arc::new(items)))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut items = std::collections::BTreeMap::new();
                while let Some((key, value)) = access.next_element()? {
                    if items.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("duplicate key in map entry sequence"));
                    }
                }
                Ok(RvMap(Arc::new(items)))
            }
        }
        let visitor = MapVisitor(std::marker::PhantomData);
        if deserializer.is_human_readable() {
            deserializer.deserialize_any(visitor)
        } else {
            deserializer.deserialize_map(visitor)
        }
    }
}

impl<K: Ord + Clone, V: Clone> RvMap<K, V> {
    pub fn new() -> Self {
        Self(Arc::new(std::collections::BTreeMap::new()))
    }
    pub fn entries(&self) -> impl Iterator<Item = (&K, &V)> {
        self.0.iter()
    }

    pub fn pairs(&self) -> impl Iterator<Item = (K, V)> + '_ {
        self.entries()
            .map(|(key, value)| (key.clone(), value.clone()))
    }

    pub fn take_key(&mut self, key: K) -> Option<V> {
        if !self.0.contains_key(&key) {
            return None;
        }
        Arc::make_mut(&mut self.0).remove(&key)
    }
    pub fn insert(&mut self, key: K, value: V) {
        Arc::make_mut(&mut self.0).insert(key, value);
    }
}

pub async fn rv_map_len<K: Ord, V>(values: RvMap<K, V>) -> u64 {
    values.0.len() as u64
}

pub async fn rv_map_contains<K: Ord, V>(values: RvMap<K, V>, key: K) -> bool {
    values.0.contains_key(&key)
}

pub async fn rv_map_get<K: Ord, V: Clone>(values: RvMap<K, V>, key: K) -> Option<V> {
    values.0.get(&key).cloned()
}

/// Value at the greatest key strictly below the requested upper bound.
pub async fn rv_map_get_before<K: Ord, V: Clone>(values: RvMap<K, V>, end: K) -> Option<V> {
    values.0.range(..end).next_back().map(|(_, value)| value.clone())
}

pub async fn rv_map_keys<K: Ord + Clone, V>(values: RvMap<K, V>) -> RvList<K> {
    RvList::new(values.0.keys().cloned().collect())
}

pub async fn rv_map_values<K: Ord, V: Clone>(values: RvMap<K, V>) -> RvList<V> {
    let items = match Arc::try_unwrap(values.0) {
        Ok(table) => table.into_values().collect(),
        Err(table) => table.values().cloned().collect(),
    };
    RvList::from_vec(items)
}
