use std::borrow::Borrow;
use excore::hash::Hash;
use exindexmap::IndexMap;

/// `std::collections::HashMap`, a thin wrapper over `IndexMap`.
pub struct HashMap<K, V> {
    map: IndexMap<K, V>,
}

impl<K, V> HashMap<K, V> {
    pub fn new() -> HashMap<K, V> {
        HashMap {
            map: IndexMap::new(),
        }
    }

    pub fn with_capacity(capacity: usize) -> HashMap<K, V> {
        HashMap {
            map: IndexMap::with_capacity(capacity),
        }
    }

    // the hasher `S` of std is not in C# (the maps hash with FNV-1a): the method is generic for the
    // C# types of the hashers that callers give
    pub fn with_hasher<S>(_hasher: S) -> HashMap<K, V> {
        Self::new()
    }

    pub fn with_capacity_and_hasher<S>(capacity: usize, _hasher: S) -> HashMap<K, V> {
        Self::with_capacity(capacity)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn retain(&mut self, keep: impl FnMut(&K, &mut V) -> bool) {
        self.map.retain(keep)
    }

    pub fn clear(&mut self) {
        self.map.clear()
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values()
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.map.values_mut()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.map.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.map.iter_mut()
    }

    pub fn into_keys(self) -> impl Iterator<Item = K> {
        self.map.into_keys()
    }

    pub fn into_values(self) -> impl Iterator<Item = V> {
        self.map.into_values()
    }
}

impl<K, Q: ?Sized, V> excore::ops::index::Index<&Q> for HashMap<K, V>
where
    K: Eq + Hash + Borrow<Q>,
    Q: Eq + Hash,
{
    type Output = V;

    fn index(&self, key: &Q) -> &V {
        match self.get(key) {
            Some(value) => value,
            None => panic!("key not found in HashMap"),
        }
    }
}

impl<K: Eq + Hash, V> HashMap<K, V> {
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.map.insert(key, value)
    }

    pub fn get<Q: ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq,
    {
        self.map.get(key)
    }

    pub fn get_mut<Q: ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq,
    {
        self.map.get_mut(key)
    }

    pub fn get_key_value<Q: ?Sized>(&self, key: &Q) -> Option<(&K, &V)>
    where
        K: Borrow<Q>,
        Q: Hash + Eq,
    {
        self.map.get_key_value(key)
    }

    pub fn contains_key<Q: ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq,
    {
        self.map.contains_key(key)
    }

    pub fn remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq,
    {
        self.map.swap_remove(key)
    }

    pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
        let hash = exindexmap::map::hash_key(&key);
        match self.map.get_index_of(&key) {
            Some(index) => Entry::Occupied(OccupiedEntry {
                map: &mut self.map,
                index,
            }),
            None => Entry::Vacant(VacantEntry {
                map: &mut self.map,
                hash,
                key,
            }),
        }
    }
}

impl<K: Eq + Hash, V> FromIterator<(K, V)> for HashMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iterable: I) -> HashMap<K, V> {
        HashMap {
            map: IndexMap::from_iter(iterable),
        }
    }
}

impl<K: Eq + Hash, V> Extend<(K, V)> for HashMap<K, V> {
    fn extend<T: IntoIterator<Item = (K, V)>>(&mut self, iter: T) {
        self.map.extend(iter)
    }
}

impl<K, V> IntoIterator for HashMap<K, V> {
    type Item = (K, V);
    type IntoIter = exindexmap::map::IntoIter<K, V>;

    fn into_iter(self) -> exindexmap::map::IntoIter<K, V> {
        self.map.into_iter()
    }
}

impl<K, V> Default for HashMap<K, V> {
    fn default() -> HashMap<K, V> {
        HashMap::new()
    }
}

impl<K: Clone, V: Clone> Clone for HashMap<K, V> {
    fn clone(&self) -> HashMap<K, V> {
        HashMap {
            map: self.map.clone(),
        }
    }
}

// the order of the entries does not matter, as std's
impl<K, V> excore::cmp::PartialEq for HashMap<K, V>
where
    K: Eq + Hash,
    V: excore::cmp::PartialEq,
{
    fn eq(&self, other: &HashMap<K, V>) -> bool {
        excore::cmp::PartialEq::eq(&self.map, &other.map)
    }
}

impl<K, V> excore::cmp::Eq for HashMap<K, V>
where
    K: Eq + Hash,
    V: excore::cmp::Eq,
{
}

pub enum Entry<'a, K, V> {
    Occupied(OccupiedEntry<'a, K, V>),
    Vacant(VacantEntry<'a, K, V>),
}

pub struct OccupiedEntry<'a, K, V> {
    map: &'a mut IndexMap<K, V>,
    index: usize,
}

pub struct VacantEntry<'a, K, V> {
    map: &'a mut IndexMap<K, V>,
    hash: u64,
    key: K,
}

impl<'a, K, V> Entry<'a, K, V> {
    pub fn or_insert(self, default: V) -> &'a mut V {
        match self {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(default),
        }
    }

    pub fn or_insert_with(self, default: impl FnOnce() -> V) -> &'a mut V {
        match self {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(default()),
        }
    }

    pub fn key(&self) -> &K {
        match self {
            Entry::Occupied(entry) => entry.key(),
            Entry::Vacant(entry) => entry.key(),
        }
    }
}

impl<'a, K, V> OccupiedEntry<'a, K, V> {
    pub fn key(&self) -> &K {
        self.map.get_index(self.index).unwrap().0
    }

    pub fn get(&self) -> &V {
        self.map.get_index(self.index).unwrap().1
    }

    pub fn get_mut(&mut self) -> &mut V {
        self.map.get_index_mut(self.index).unwrap().1
    }

    pub fn into_mut(self) -> &'a mut V {
        self.map.get_index_mut(self.index).unwrap().1
    }

    pub fn insert(&mut self, value: V) -> V {
        self.map.replace_index_value(self.index, value)
    }

    pub fn remove(self) -> V {
        self.map.swap_remove_index(self.index).unwrap().1
    }
}

impl<'a, K, V> VacantEntry<'a, K, V> {
    pub fn key(&self) -> &K {
        &self.key
    }

    pub fn insert(self, value: V) -> &'a mut V {
        let index = self.map.len();
        // not `insert`, which has the bounds that the entry does not
        self.map.push_new(self.hash, self.key, value);
        self.map.get_index_mut(index).unwrap().1
    }
}

impl<'a, K, V: Default> Entry<'a, K, V> {
    pub fn or_default(self) -> &'a mut V {
        match self {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(V::default()),
        }
    }
}

impl<K: excore::fmt::Debug, V: excore::fmt::Debug> excore::fmt::Debug for HashMap<K, V> {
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
