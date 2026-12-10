use std::future::Future;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[cfg(not(feature = "shared-runtime"))]
use std::{
    sync::Mutex,
    task::{Context, Poll, Wake, Waker},
};
#[cfg(not(feature = "shared-runtime"))]
include!("seed_executor.rs");
#[cfg(feature = "shared-runtime")]
include!("../stdlib/executor.rs");

pub async fn rv_clamp(value: f32, lower: f32, upper: f32) -> f32 {
    value.clamp(lower, upper)
}

pub async fn rv_sqrt(value: f32) -> f32 {
    value.sqrt()
}

pub async fn rv_f32_text(value: f32) -> String {
    format!("{:?}", f64::from(value))
}

pub async fn rv_byte_at(data: Arc<[u8]>, index: u64) -> u64 {
    usize::try_from(index)
        .ok()
        .and_then(|i| data.get(i))
        .map_or(256, |b| u64::from(*b))
}

pub async fn rv_bool_then_some<T>(condition: bool, value: T) -> Option<T> {
    condition.then_some(value)
}
pub async fn rv_option_unwrap_or<T>(value: Option<T>, default: T) -> T {
    value.unwrap_or(default)
}
pub async fn rv_option_ok_or<T, E>(value: Option<T>, error: E) -> Result<T, E> {
    value.ok_or(error)
}
pub async fn rv_int_text(value: u64) -> String {
    value.to_string()
}

pub async fn rv_write_bytes(path: String, data: Arc<[u8]>) {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    worker(move || {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dest = Path::new(&path);
        let (temporary, mut file) = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let temporary = dest.with_file_name(format!(".rustv-{}-{id}.tmp", std::process::id()));
            if temporary == dest {
                continue;
            }
            match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temporary)
            {
                Ok(file) => break (temporary, file),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{path}: {e}"),
            }
        };
        let result = file.write_all(&data).and_then(|_| file.flush());
        drop(file);
        if let Err(error) = result.and_then(|_| std::fs::rename(&temporary, dest)) {
            let _ = std::fs::remove_file(temporary);
            panic!("{path}: {error}");
        }
    })
    .await
}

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

    pub fn append(&mut self, value: T) {
        Arc::make_mut(&mut self.0).push(value);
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

pub async fn rv_list_len<T>(values: RvList<T>) -> u64 {
    values.0.len() as u64
}

// UTF-8 whitespace width at a byte offset, or zero for other input.
pub async fn rv_whitespace_width(data: Arc<[u8]>, index: u64) -> u64 {
    let Some(rest) = usize::try_from(index).ok().and_then(|i| data.get(i..)) else {
        return 0;
    };
    let Some(&first) = rest.first() else { return 0 };
    if first < 128 {
        return u64::from(char::from(first).is_whitespace());
    }
    let width = match first {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return 0,
    };
    let scalar = rest
        .get(..width)
        .and_then(|s| std::str::from_utf8(s).ok())
        .and_then(|s| s.chars().next());
    if scalar.is_some_and(char::is_whitespace) {
        width as u64
    } else {
        0
    }
}

pub async fn rv_sort_keys<T: Clone, K: Ord, F: Future<Output = K>>(
    list: RvList<T>,
    key: impl Fn(T) -> F,
) -> RvList<T> {
    let mut keyed = Vec::with_capacity(list.0.len());
    for item in list.elements() {
        let k = key(item.clone()).await;
        keyed.push((k, item));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    RvList::new(keyed.into_iter().map(|(_, v)| v).collect())
}

pub trait RvExitStatus {
    fn exit_status(self) -> std::process::ExitCode;
}
impl RvExitStatus for () {
    fn exit_status(self) -> std::process::ExitCode {
        std::process::ExitCode::SUCCESS
    }
}
impl RvExitStatus for u64 {
    fn exit_status(self) -> std::process::ExitCode {
        std::process::ExitCode::from(u8::try_from(self).unwrap_or(1))
    }
}

pub async fn rv_list_get<T: Clone>(values: RvList<T>, index: u64) -> Option<T> {
    usize::try_from(index)
        .ok()
        .and_then(|i| values.0.get(i))
        .cloned()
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

pub async fn rv_map_get<K: Ord, V: Clone>(values: RvMap<K, V>, key: K) -> Option<V> {
    values.0.get(&key).cloned()
}
pub async fn rv_map_keys<K: Ord + Clone, V>(values: RvMap<K, V>) -> RvList<K> {
    RvList::new(values.0.keys().cloned().collect())
}
