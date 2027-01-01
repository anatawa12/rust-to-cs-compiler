use excore::hash::{Hash, Hasher};
use equivalent::Equivalent;

mod entry;
mod iter;

pub use self::entry::Entry;
pub use self::iter::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
pub use crate::inner::{OccupiedEntry, VacantEntry};

/// A hash map that keeps the insertion order of the entries.
#[cfg_attr(r2cs_default_keys, r2cs_default_key_equality)]
pub struct IndexMap<K, V> {
    pub(crate) entries: Vec<Bucket<K, V>>,
    indices: RawIndex<K>,
}

#[derive(Clone)]
pub(crate) struct Bucket<K, V> {
    pub(crate) key: K,
    pub(crate) value: V,
}

impl<K, V> Bucket<K, V> {
    fn replace_value(&mut self, value: V) -> V {
        core::mem::replace(&mut self.value, value)
    }
}

impl<K, V> IndexMap<K, V> {
    pub fn new() -> IndexMap<K, V> {
        IndexMap {
            entries: Vec::new(),
            indices: RawIndex::<K>::new(),
        }
    }

    /// The hasher builder is not used: the keys are hashed by FNV-1a (`hash_key`).
    pub fn with_capacity_and_hasher<S>(capacity: usize, _hash_builder: S) -> IndexMap<K, V> {
        IndexMap::with_capacity(capacity)
    }

    pub fn with_capacity(capacity: usize) -> IndexMap<K, V> {
        IndexMap {
            entries: Vec::with_capacity(capacity),
            indices: RawIndex::<K>::new(),
        }
    }

    pub fn reserve(&mut self, additional: usize) {
        self.entries.reserve(additional);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn find<Q: ?Sized>(&self, key: &Q) -> Option<usize> {
        self.indices.find(key)
    }

    /// Not in indexmap. Adds an entry whose key is not in the map, for `VacantEntry::insert` of
    /// std's `HashMap`, which has no bounds: `init_index` was called before.
    #[doc(hidden)]
    pub fn push_new(&mut self, key: K, value: V) {
        self.entries.push(Bucket { key, value });
        let index = self.entries.len() - 1;
        self.indices.insert(&self.entries[index].key, index);
    }

    pub fn get<Q: ?Sized + Hash + Equivalent<K>>(&self, key: &Q) -> Option<&V> {
        match self.find(key) {
            Some(i) => Some(&self.entries[i].value),
            None => None,
        }
    }

    pub fn get_mut<Q: ?Sized + Hash + Equivalent<K>>(&mut self, key: &Q) -> Option<&mut V> {
        match self.find(key) {
            Some(i) => Some(&mut self.entries[i].value),
            None => None,
        }
    }

    pub fn get_key_value<Q: ?Sized + Hash + Equivalent<K>>(&self, key: &Q) -> Option<(&K, &V)> {
        match self.find(key) {
            Some(i) => {
                let bucket = &self.entries[i];
                Some((&bucket.key, &bucket.value))
            }
            None => None,
        }
    }

    pub fn get_index_of<Q: ?Sized + Hash + Equivalent<K>>(&self, key: &Q) -> Option<usize> {
        self.find(key)
    }

    pub fn contains_key<Q: ?Sized + Hash + Equivalent<K>>(&self, key: &Q) -> bool {
        self.find(key).is_some()
    }

    pub fn get_index(&self, index: usize) -> Option<(&K, &V)> {
        if index < self.entries.len() {
            let bucket = &self.entries[index];
            Some((&bucket.key, &bucket.value))
        } else {
            None
        }
    }

    pub fn get_index_mut(&mut self, index: usize) -> Option<(&K, &mut V)> {
        if index < self.entries.len() {
            let bucket = &mut self.entries[index];
            Some((&bucket.key, &mut bucket.value))
        } else {
            None
        }
    }

    /// Not in indexmap. Replaces the value at the index, for `OccupiedEntry::insert` of std's
    /// `HashMap`: assigning through `get_index_mut` is not reflected in C#.
    #[doc(hidden)]
    pub fn replace_index_value(&mut self, index: usize, value: V) -> V {
        self.entries[index].replace_value(value)
    }

    pub fn swap_remove_index(&mut self, index: usize) -> Option<(K, V)> {
        if index < self.entries.len() {
            let removed = self.entries.swap_remove(index);
            self.indices.erase(&removed.key);
            if index < self.entries.len() {
                self.indices.insert(&self.entries[index].key, index);
            }
            Some((removed.key, removed.value))
        } else {
            None
        }
    }

    /// Removes the entry at the index by shifting the following entries. This keeps the order.
    pub fn shift_remove_index(&mut self, index: usize) -> Option<(K, V)> {
        if index < self.entries.len() {
            let removed = self.entries.remove(index);
            self.indices.erase(&removed.key);
            let mut i = index;
            while i < self.entries.len() {
                self.indices.insert(&self.entries[i].key, i);
                i += 1;
            }
            Some((removed.key, removed.value))
        } else {
            None
        }
    }

    /// Deprecated in indexmap 2 in favor of `swap_remove`, which it is the same as.
    pub fn remove<Q: ?Sized + Hash + Equivalent<K>>(&mut self, key: &Q) -> Option<V> {
        self.swap_remove(key)
    }

    /// Removes the entry by swapping it with the last one. This changes the order.
    pub fn swap_remove<Q: ?Sized + Hash + Equivalent<K>>(&mut self, key: &Q) -> Option<V> {
        match self.find(key) {
            Some(index) => self.swap_remove_index(index).map(|(_, value)| value),
            None => None,
        }
    }

    /// Removes the entry by shifting the following entries. This keeps the order.
    pub fn shift_remove<Q: ?Sized + Hash + Equivalent<K>>(&mut self, key: &Q) -> Option<V> {
        match self.find(key) {
            Some(index) => self.shift_remove_index(index).map(|(_, value)| value),
            None => None,
        }
    }

    /// Removes the entry by swapping it with the last one. This changes the order.
    pub fn swap_remove_entry<Q: ?Sized + Hash + Equivalent<K>>(&mut self, key: &Q) -> Option<(K, V)> {
        match self.find(key) {
            Some(index) => self.swap_remove_index(index),
            None => None,
        }
    }

    /// Removes the entry by shifting the following entries. This keeps the order.
    pub fn shift_remove_entry<Q: ?Sized + Hash + Equivalent<K>>(&mut self, key: &Q) -> Option<(K, V)> {
        match self.find(key) {
            Some(index) => self.shift_remove_index(index),
            None => None,
        }
    }

    pub fn sort_unstable_keys(&mut self)
    where
        K: Ord,
    {
        self.entries.sort_unstable_by(|a, b| Ord::cmp(&a.key, &b.key));
        self.rebuild_indices();
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
        self.entries.retain_mut(|b| keep(&b.key, &mut b.value));
        self.rebuild_indices();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.indices.clear();
    }

    fn rebuild_indices(&mut self) {
        self.indices.clear();
        let mut i = 0;
        while i < self.entries.len() {
            self.indices.insert(&self.entries[i].key, i);
            i += 1;
        }
    }

    #[cfg_attr(r2cs, r2cs_cs = "IterEntries({self}.f_entries, b => b.f_key)")]
    pub fn keys(&self) -> Keys<'_, K, V> {
        Keys::new(self.entries.iter())
    }

    #[cfg_attr(r2cs, r2cs_cs = "IterEntries({self}.f_entries, b => b.f_value)")]
    pub fn values(&self) -> Values<'_, K, V> {
        Values::new(self.entries.iter())
    }

    #[cfg_attr(r2cs, r2cs_cs = "IterEntries({self}.f_entries, b => b.f_value)")]
    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        ValuesMut::new(self.entries.iter_mut())
    }

    #[cfg_attr(r2cs, r2cs_cs = "IterEntries({self}.f_entries, b => (b.f_key, b.f_value))")]
    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter::new(self.entries.iter())
    }

    #[cfg_attr(r2cs, r2cs_cs = "IterEntries({self}.f_entries, b => (b.f_key, b.f_value))")]
    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        IterMut::new(self.entries.iter_mut())
    }

    #[cfg_attr(r2cs, r2cs_cs = "IterEntries({self}.f_entries, b => b.f_key)")]
    pub fn into_keys(self) -> IntoKeys<K, V> {
        IntoKeys::new(self.entries.into_iter())
    }

    #[cfg_attr(r2cs, r2cs_cs = "IterEntries({self}.f_entries, b => b.f_value)")]
    pub fn into_values(self) -> IntoValues<K, V> {
        IntoValues::new(self.entries.into_iter())
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.m_Iter()")]
    pub(crate) fn into_entries(self) -> IntoIter<K, V> {
        IntoIter::new(self.entries.into_iter())
    }
}

impl<K: Hash + Eq, V> IndexMap<K, V> {
    /// Not in indexmap. Makes the hash table, for `push_new`.
    #[doc(hidden)]
    pub fn init_index(&mut self) {
        self.indices.init();
    }

    pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
        self.indices.init();
        match self.find(&key) {
            Some(index) => Entry::Occupied(OccupiedEntry::new(self, index)),
            None => Entry::Vacant(VacantEntry::new(self, key)),
        }
    }

    /// Inserts the entry at the index, shifting the following entries. If the key is in the map,
    /// its entry is moved to the index and its value is replaced.
    pub fn shift_insert(&mut self, index: usize, key: K, value: V) -> Option<V> {
        self.indices.init();
        match self.find(&key) {
            Some(i) => {
                let old = self.entries[i].replace_value(value);
                let bucket = self.entries.remove(i);
                self.entries.insert(index, bucket);
                self.rebuild_indices();
                Some(old)
            }
            None => {
                self.entries.insert(index, Bucket { key, value });
                self.rebuild_indices();
                None
            }
        }
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.indices.init();
        match self.find(&key) {
            Some(i) => Some(self.entries[i].replace_value(value)),
            None => {
                self.push_new(key, value);
                None
            }
        }
    }
}

impl<K: Hash + Eq, V> FromIterator<(K, V)> for IndexMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iterable: I) -> IndexMap<K, V> {
        let mut map = IndexMap::new();
        map.extend(iterable);
        map
    }
}

impl<K: Hash + Eq, V> Extend<(K, V)> for IndexMap<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iterable: I) {
        for (key, value) in iterable {
            self.insert(key, value);
        }
    }
}

impl<K, V, Q: ?Sized> excore::ops::index::Index<&Q> for IndexMap<K, V>
where
    Q: Hash + Equivalent<K>,
{
    type Output = V;

    fn index(&self, key: &Q) -> &V {
        match self.get(key) {
            Some(value) => value,
            None => panic!("IndexMap: key not found"),
        }
    }
}

impl<K, V1, V2> excore::cmp::PartialEq<IndexMap<K, V2>> for IndexMap<K, V1>
where
    K: Hash + Eq,
    V1: excore::cmp::PartialEq<V2>,
{
    fn eq(&self, other: &IndexMap<K, V2>) -> bool {
        if self.len() != other.len() {
            return false;
        }
        for (key, value) in self.iter() {
            match other.get(key) {
                Some(v) => {
                    if !excore::cmp::PartialEq::eq(value, v) {
                        return false;
                    }
                }
                None => return false,
            }
        }
        true
    }
}

impl<K, V> excore::cmp::Eq for IndexMap<K, V>
where
    K: Eq + Hash,
    V: excore::cmp::Eq,
{
}

impl<K, V> Default for IndexMap<K, V> {
    fn default() -> IndexMap<K, V> {
        IndexMap::new()
    }
}

impl<K: Clone, V: Clone> Clone for IndexMap<K, V> {
    fn clone(&self) -> IndexMap<K, V> {
        IndexMap {
            entries: self.entries.clone(),
            indices: self.indices.copy(),
        }
    }
}

/// Not in indexmap. The hash of a key, by FNV-1a (`hash_builder` of indexmap is not supported).
#[doc(hidden)]
pub fn hash_key<Q: ?Sized + Hash>(key: &Q) -> u64 {
    let mut hasher = KeyHasher {
        state: 0xcbf2_9ce4_8422_2325,
    };
    key.hash(&mut hasher);
    hasher.finish()
}

struct KeyHasher {
    state: u64,
}

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.state
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// Key -> the index in `entries`: a `Dictionary` of C# that hashes and compares the keys with the
/// witnesses given to `init` (`new` has no bounds). It must be called before `insert`.
#[cfg_attr(r2cs_default_keys, r2cs_default_key_equality)]
struct RawIndex<K> {
    #[cfg(not(r2cs))]
    _f: core::marker::PhantomData<K>,
}

impl<K> RawIndex<K> {
    #[cfg_attr(r2cs, r2cs_native)]
    fn new() -> RawIndex<K> {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn init(&mut self) where K: Hash + Eq {}

    #[cfg_attr(r2cs, r2cs_native)]
    fn copy(&self) -> RawIndex<K> {
        unimplemented!()
    }

    /// `Q` is of the C# type of `K` (`str` for `String`). Other keys (`[u8]` for `Vec<u8>`) fail in
    /// the cast.
    #[cfg_attr(r2cs, r2cs_native)]
    fn find<Q: ?Sized>(&self, _key: &Q) -> Option<usize> {
        None
    }

    /// Adds the key or changes its index.
    #[cfg_attr(r2cs, r2cs_native)]
    fn insert(&mut self, _key: &K, _index: usize) {}

    #[cfg_attr(r2cs, r2cs_native)]
    fn erase(&mut self, _key: &K) {}

    #[cfg_attr(r2cs, r2cs_native)]
    fn clear(&mut self) {}
}

impl<K: excore::fmt::Debug, V: excore::fmt::Debug> excore::fmt::Debug for IndexMap<K, V> {
    // `debug_map` of the real one (without the `{:#?}` form)
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        f.write_str("{")?;
        for (index, (key, value)) in self.iter().enumerate() {
            if index != 0 {
                f.write_str(", ")?;
            }
            excore::fmt::Debug::fmt(key, f)?;
            f.write_str(": ")?;
            excore::fmt::Debug::fmt(value, f)?;
        }
        f.write_str("}")
    }
}
