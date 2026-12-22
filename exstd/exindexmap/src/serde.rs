//! indexmap src/serde.rs (the serde feature): the impls for `IndexMap`, against the real serde_core
//! as exserde_json does (the C# names are those of exserde_core). `IndexSet` and `IntoDeserializer`
//! are not here: exindexmap has no `IndexSet`, and nothing uses the other.

use serde_core::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_core::ser::{Serialize, Serializer};

use core::fmt::{self, Formatter};
use core::marker::PhantomData;
use excore::hash::Hash;

use crate::IndexMap;

/// Limit our preallocated capacity from a deserializer `size_hint()` (indexmap counts the size of a
/// bucket; this the entries).
fn cautious_capacity(hint: Option<usize>) -> usize {
    Ord::min(hint.unwrap_or(0), 4096)
}

impl<K, V> Serialize for IndexMap<K, V>
where
    K: Serialize,
    V: Serialize,
{
    fn serialize<T>(&self, serializer: T) -> Result<T::Ok, T::Error>
    where
        T: Serializer,
    {
        serializer.collect_map(self)
    }
}

struct IndexMapVisitor<K, V>(PhantomData<(K, V)>);

impl<'de, K, V> Visitor<'de> for IndexMapVisitor<K, V>
where
    K: Deserialize<'de> + Eq + Hash,
    V: Deserialize<'de>,
{
    type Value = IndexMap<K, V>;

    fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("a map")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let capacity = cautious_capacity(map.size_hint());
        let mut values = IndexMap::with_capacity(capacity);

        while let Some((key, value)) = map.next_entry()? {
            values.insert(key, value);
        }

        Ok(values)
    }
}

impl<'de, K, V> Deserialize<'de> for IndexMap<K, V>
where
    K: Deserialize<'de> + Eq + Hash,
    V: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(IndexMapVisitor(PhantomData))
    }
}
