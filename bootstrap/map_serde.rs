// JSON data producers can use either an object or a sequence of typed key/value
// pairs, especially for sparse vectors with numeric keys. Decode both directly
// into the shared map without allocating an intermediate JSON document.
impl<'de, K: Ord + serde::Deserialize<'de>, V: serde::Deserialize<'de>> serde::Deserialize<'de>
    for RvMap<K, V>
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapVisitor<K, V>(std::marker::PhantomData<(K, V)>);
        impl<'de, K: Ord + serde::Deserialize<'de>, V: serde::Deserialize<'de>>
            serde::de::Visitor<'de> for MapVisitor<K, V>
        {
            type Value = RvMap<K, V>;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a map or a sequence of key/value pairs")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut access: A,
            ) -> Result<Self::Value, A::Error> {
                let mut items = std::collections::BTreeMap::new();
                while let Some((key, value)) = access.next_entry()? {
                    items.insert(key, value);
                }
                Ok(RvMap(Arc::new(items)))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut access: A,
            ) -> Result<Self::Value, A::Error> {
                let mut items = std::collections::BTreeMap::new();
                while let Some((key, value)) = access.next_element()? {
                    if items.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom(
                            "duplicate key in map entry sequence",
                        ));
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
