use crate::map::IndexMap;

/// An entry of a key in the map.
pub struct OccupiedEntry<'a, K, V> {
    map: &'a mut IndexMap<K, V>,
    index: usize,
}

impl<'a, K, V> OccupiedEntry<'a, K, V> {
    pub(crate) fn new(map: &'a mut IndexMap<K, V>, index: usize) -> OccupiedEntry<'a, K, V> {
        OccupiedEntry { map, index }
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn key(&self) -> &K {
        &self.map.entries[self.index].key
    }

    pub fn get(&self) -> &V {
        &self.map.entries[self.index].value
    }

    pub fn get_mut(&mut self) -> &mut V {
        &mut self.map.entries[self.index].value
    }

    pub fn into_mut(self) -> &'a mut V {
        &mut self.map.entries[self.index].value
    }

    pub fn insert(&mut self, value: V) -> V {
        self.map.replace_index_value(self.index, value)
    }

    /// Deprecated in indexmap 2 in favor of `swap_remove`, which it is the same as.
    pub fn remove(self) -> V {
        self.swap_remove()
    }

    pub fn swap_remove(self) -> V {
        self.swap_remove_entry().1
    }

    pub fn shift_remove(self) -> V {
        self.shift_remove_entry().1
    }

    /// Deprecated in indexmap 2 in favor of `swap_remove_entry`, which it is the same as.
    pub fn remove_entry(self) -> (K, V) {
        self.swap_remove_entry()
    }

    pub fn swap_remove_entry(self) -> (K, V) {
        self.map.swap_remove_index(self.index).unwrap()
    }

    pub fn shift_remove_entry(self) -> (K, V) {
        self.map.shift_remove_index(self.index).unwrap()
    }
}

/// An entry of a key that is not in the map.
pub struct VacantEntry<'a, K, V> {
    map: &'a mut IndexMap<K, V>,
    hash: u64,
    key: K,
}

impl<'a, K, V> VacantEntry<'a, K, V> {
    pub(crate) fn new(map: &'a mut IndexMap<K, V>, hash: u64, key: K) -> VacantEntry<'a, K, V> {
        VacantEntry { map, hash, key }
    }

    /// The index the entry would be inserted at.
    pub fn index(&self) -> usize {
        self.map.len()
    }

    pub fn key(&self) -> &K {
        &self.key
    }

    pub fn into_key(self) -> K {
        self.key
    }

    pub fn insert(self, value: V) -> &'a mut V {
        let index = self.map.len();
        self.map.push_new(self.hash, self.key, value);
        &mut self.map.entries[index].value
    }

    pub fn insert_entry(self, value: V) -> OccupiedEntry<'a, K, V> {
        let index = self.map.len();
        self.map.push_new(self.hash, self.key, value);
        OccupiedEntry::new(self.map, index)
    }
}
