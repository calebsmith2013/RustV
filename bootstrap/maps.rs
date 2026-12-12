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

impl<K: Ord, V> RvMap<K, V> {
    pub fn new() -> Self {
        Self(Arc::new(std::collections::BTreeMap::new()))
    }
    pub fn entries(&self) -> impl Iterator<Item = (&K, &V)> {
        self.0.iter()
    }
}

impl<K: Ord + Clone, V: Clone> RvMap<K, V> {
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
    let items = match Arc::try_unwrap(values.0) {
        Ok(table) => table.into_keys().collect(),
        Err(table) => table.keys().cloned().collect(),
    };
    RvList::from_vec(items)
}

pub async fn rv_map_values<K: Ord, V: Clone>(values: RvMap<K, V>) -> RvList<V> {
    let items = match Arc::try_unwrap(values.0) {
        Ok(table) => table.into_values().collect(),
        Err(table) => table.values().cloned().collect(),
    };
    RvList::from_vec(items)
}

#[derive(Clone)]
pub struct RvMapKeys<K: Ord, V>(RvMap<K, V>);

pub async fn rv_map_iter_keys<K: Ord, V>(table: RvMap<K, V>) -> RvMapKeys<K, V> {
    RvMapKeys(table)
}

impl<K: Ord + Clone, V> RvSequence for RvMapKeys<K, V> {
    type Item = K;

    fn elements(&self) -> impl Iterator<Item = K> + '_ {
        self.0.entries().map(|(key, _)| key.clone())
    }
}

#[derive(Clone)]
pub struct RvMapValues<K: Ord, V>(RvMap<K, V>);

pub async fn rv_map_iter_values<K: Ord, V>(table: RvMap<K, V>) -> RvMapValues<K, V> {
    RvMapValues(table)
}

impl<K: Ord, V: Clone> RvSequence for RvMapValues<K, V> {
    type Item = V;

    fn elements(&self) -> impl Iterator<Item = V> + '_ {
        self.0.entries().map(|(_, value)| value.clone())
    }
}
