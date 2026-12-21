/// A hash map that keeps the insertion order of the entries.
pub struct IndexMap<K, V> {
    entries: Vec<Bucket<K, V>>,
    indices: RawIndex,
}

/// An entry. Public only because it appears in `IntoIter`; the fields are private.
#[derive(Clone)]
pub struct Bucket<K, V> {
    hash: u64,
    key: K,
    value: V,
}

impl<K, V> Bucket<K, V> {
    fn into_pair(self) -> (K, V) {
        (self.key, self.value)
    }

    fn replace_value(&mut self, value: V) -> V {
        core::mem::replace(&mut self.value, value)
    }
}

impl<K, V> IndexMap<K, V> {
    pub fn new() -> IndexMap<K, V> {
        IndexMap {
            entries: Vec::new(),
            indices: RawIndex::new(),
        }
    }

    pub fn with_capacity(capacity: usize) -> IndexMap<K, V> {
        IndexMap {
            entries: Vec::with_capacity(capacity),
            indices: RawIndex::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn find<Q: ?Sized>(&self, hash: u64, key: &Q) -> Option<usize> {
        self.indices
            .find(hash, |i| key_eq(&self.entries[i].key, key))
    }

    /// Not in indexmap. `insert` without the bounds, for `VacantEntry::insert` of std's `HashMap`.
    // TODO: with the witnesses of `Hash`
    #[doc(hidden)]
    pub fn insert_unbounded(&mut self, key: K, value: V) -> Option<V> {
        let hash = hash_of(&key);
        match self.find(hash, &key) {
            Some(i) => Some(self.entries[i].replace_value(value)),
            None => {
                self.indices.insert(hash, self.entries.len());
                self.entries.push(Bucket { hash, key, value });
                None
            }
        }
    }

    pub fn get<Q: ?Sized>(&self, key: &Q) -> Option<&V> {
        match self.find(hash_of(key), key) {
            Some(i) => Some(&self.entries[i].value),
            None => None,
        }
    }

    pub fn get_mut<Q: ?Sized>(&mut self, key: &Q) -> Option<&mut V> {
        match self.find(hash_of(key), key) {
            Some(i) => Some(&mut self.entries[i].value),
            None => None,
        }
    }

    pub fn get_key_value<Q: ?Sized>(&self, key: &Q) -> Option<(&K, &V)> {
        match self.find(hash_of(key), key) {
            Some(i) => {
                let bucket = &self.entries[i];
                Some((&bucket.key, &bucket.value))
            }
            None => None,
        }
    }

    pub fn get_index_of<Q: ?Sized>(&self, key: &Q) -> Option<usize> {
        self.find(hash_of(key), key)
    }

    pub fn contains_key<Q: ?Sized>(&self, key: &Q) -> bool {
        self.find(hash_of(key), key).is_some()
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
            let hash = self.entries[index].hash;
            self.indices.erase(hash, index);
            let last = self.entries.len() - 1;
            let removed = self.entries.swap_remove(index);
            if index != last {
                self.indices.replace(self.entries[index].hash, last, index);
            }
            Some((removed.key, removed.value))
        } else {
            None
        }
    }

    /// Deprecated in indexmap 2 in favor of `swap_remove`, which it is the same as.
    pub fn remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V> {
        self.swap_remove(key)
    }

    /// Removes the entry by swapping it with the last one. This changes the order.
    pub fn swap_remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V> {
        let hash = hash_of(key);
        // not `?` nor `return` in a match: the transpiler does not support early return
        // from an expression yet
        match self.find(hash, key) {
            Some(index) => {
                self.indices.erase(hash, index);
                let last = self.entries.len() - 1;
                let removed = self.entries.swap_remove(index);
                if index != last {
                    self.indices.replace(self.entries[index].hash, last, index);
                }
                Some(removed.value)
            }
            None => None,
        }
    }

    /// Removes the entry by shifting the following entries. This keeps the order.
    pub fn shift_remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V> {
        let hash = hash_of(key);
        match self.find(hash, key) {
            Some(index) => {
                self.indices.erase(hash, index);
                let removed = self.entries.remove(index);
                let mut i = index;
                while i < self.entries.len() {
                    self.indices.replace(self.entries[i].hash, i + 1, i);
                    i += 1;
                }
                Some(removed.value)
            }
            None => None,
        }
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
            self.indices.insert(self.entries[i].hash, i);
            i += 1;
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.iter().map(|b| &b.key)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.iter().map(|b| &b.value)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.entries.iter_mut().map(|b| &mut b.value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|b| (&b.key, &b.value))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.entries.iter_mut().map(|b| (&b.key, &mut b.value))
    }

    pub fn into_keys(self) -> impl Iterator<Item = K> {
        self.entries.into_iter().map(|b| b.key)
    }

    pub fn into_values(self) -> impl Iterator<Item = V> {
        self.entries.into_iter().map(|b| b.value)
    }
}

// the bounds of indexmap. The keys are compared at runtime (`key_eq`) for now.
// TODO: compare with the witnesses of the bounds, with those of `Hash` and `Equivalent`
impl<K: Eq, V> IndexMap<K, V> {
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.insert_unbounded(key, value)
    }
}

// TODO: the `Hash` bounds of indexmap (`K: Hash + Eq`)
impl<K: Eq, V> FromIterator<(K, V)> for IndexMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iterable: I) -> IndexMap<K, V> {
        let mut map = IndexMap::new();
        map.extend(iterable);
        map
    }
}

impl<K: Eq, V> Extend<(K, V)> for IndexMap<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iterable: I) {
        for (key, value) in iterable {
            self.insert(key, value);
        }
    }
}

impl<K, V> IntoIterator for IndexMap<K, V> {
    type Item = (K, V);
    type IntoIter = IntoIter<K, V>;

    fn into_iter(self) -> IntoIter<K, V> {
        (self.entries.into_iter()).map(Bucket::into_pair as fn(Bucket<K, V>) -> (K, V))
    }
}

// A custom `Iterator` impl would not be converted to `IEnumerator`, so use an adapter.
pub type IntoIter<K, V> =
    std::iter::Map<std::vec::IntoIter<Bucket<K, V>>, fn(Bucket<K, V>) -> (K, V)>;

impl<K, V> Default for IndexMap<K, V> {
    fn default() -> IndexMap<K, V> {
        IndexMap::new()
    }
}

impl<K: Clone, V: Clone> Clone for IndexMap<K, V> {
    fn clone(&self) -> IndexMap<K, V> {
        let mut map = IndexMap {
            entries: self.entries.clone(),
            indices: RawIndex::new(),
        };
        map.rebuild_indices();
        map
    }
}

/// Hash of the key with `std::hash::DefaultHasher`, dispatching `Hash` at runtime.
#[cfg_attr(r2cs, r2cs_native)]
fn hash_of<Q: ?Sized>(_key: &Q) -> u64 {
    0
}

/// Whether the key is equal to the borrowed form of a key (`k.borrow() == q`),
/// dispatching `Borrow` and `PartialEq` at runtime.
#[cfg_attr(r2cs, r2cs_native)]
fn key_eq<K, Q: ?Sized>(_k: &K, _q: &Q) -> bool {
    false
}

/// Hash -> indices of `entries`.
struct RawIndex {
    #[cfg(not(r2cs))]
    _f: (),
}

impl RawIndex {
    #[cfg_attr(r2cs, r2cs_native)]
    fn new() -> RawIndex {
        RawIndex {
            #[cfg(not(r2cs))]
            _f: (),
        }
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn find(&self, _hash: u64, _eq: impl FnMut(usize) -> bool) -> Option<usize> {
        None
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn insert(&mut self, _hash: u64, _index: usize) {}

    #[cfg_attr(r2cs, r2cs_native)]
    fn erase(&mut self, _hash: u64, _index: usize) {}

    #[cfg_attr(r2cs, r2cs_native)]
    fn replace(&mut self, _hash: u64, _old: usize, _new: usize) {}

    #[cfg_attr(r2cs, r2cs_native)]
    fn clear(&mut self) {}
}
