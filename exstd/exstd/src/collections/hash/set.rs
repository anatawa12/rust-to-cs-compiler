use exindexmap::IndexMap;

/// `std::collections::HashSet`, a thin wrapper over `IndexMap<T, ()>`.
pub struct HashSet<T> {
    map: IndexMap<T, ()>,
}

impl<T> HashSet<T> {
    pub fn new() -> HashSet<T> {
        HashSet {
            map: IndexMap::new(),
        }
    }

    pub fn with_capacity(capacity: usize) -> HashSet<T> {
        HashSet {
            map: IndexMap::with_capacity(capacity),
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Returns whether the value was newly inserted. An existing value is not replaced.
    pub fn insert(&mut self, value: T) -> bool {
        if self.map.contains_key(&value) {
            false
        } else {
            self.map.insert(value, ());
            true
        }
    }

    pub fn contains<Q: ?Sized>(&self, value: &Q) -> bool {
        self.map.contains_key(value)
    }

    pub fn remove<Q: ?Sized>(&mut self, value: &Q) -> bool {
        self.map.swap_remove(value).is_some()
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        self.map.retain(|value, _| keep(value))
    }

    pub fn clear(&mut self) {
        self.map.clear()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.map.keys()
    }

    /// Removes all values and returns them.
    #[cfg_attr(r2cs, r2cs_native)]
    pub fn drain(&mut self) -> impl Iterator<Item = T> {
        core::mem::take(&mut self.map).into_keys()
    }

    pub fn extend(&mut self, iterable: impl IntoIterator<Item = T>) {
        for value in iterable {
            self.insert(value);
        }
    }

    /// `FromIterator::from_iter`. An inherent method because excore has no `FromIterator`;
    /// `collect()` is converted to a call to this, always with an iterator.
    #[allow(clippy::should_implement_trait)]
    pub fn from_iter(mut iter: impl Iterator<Item = T>) -> HashSet<T> {
        let mut set = HashSet::new();
        while let Some(value) = iter.next() {
            set.insert(value);
        }
        set
    }
}

impl<T> IntoIterator for HashSet<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> IntoIter<T> {
        (self.map.into_iter()).map(key_of as fn((T, ())) -> T)
    }
}

pub type IntoIter<T> = core::iter::Map<exindexmap::map::IntoIter<T, ()>, fn((T, ())) -> T>;

fn key_of<T>(pair: (T, ())) -> T {
    pair.0
}

impl<T> Default for HashSet<T> {
    fn default() -> HashSet<T> {
        HashSet::new()
    }
}

impl<T: Clone> Clone for HashSet<T> {
    fn clone(&self) -> HashSet<T> {
        HashSet {
            map: self.map.clone(),
        }
    }
}
