use exindexmap::IndexMap;

/// `std::collections::HashSet`, a thin wrapper over `IndexMap<T, ()>`.
pub struct HashSet<T> {
    map: IndexMap<T, ()>,
}

impl<T> HashSet<T> {
    // `insert` without the bounds, for `extend`
    // TODO: the bounds of `Extend` / `FromIterator` (`T: Eq + Hash`)
    fn insert_unbounded(&mut self, value: T) -> bool {
        if self.map.contains_key(&value) {
            false
        } else {
            self.map.insert_unbounded(value, ());
            true
        }
    }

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
    pub fn drain(&mut self) -> impl Iterator<Item = T> {
        core::mem::take(&mut self.map).into_keys()
    }

    pub fn extend(&mut self, iterable: impl IntoIterator<Item = T>) {
        for value in iterable {
            self.insert_unbounded(value);
        }
    }
}

// the bounds of std (`T: Eq + Hash`, `Q: Hash + Eq`). The values are compared at runtime by the
// IndexMap for now.
// TODO: compare with the witnesses of the bounds, with those of `Hash` and `Borrow`
impl<T: Eq> HashSet<T> {
    /// Returns whether the value was newly inserted. An existing value is not replaced.
    pub fn insert(&mut self, value: T) -> bool {
        self.insert_unbounded(value)
    }

    pub fn contains<Q: ?Sized + Eq>(&self, value: &Q) -> bool {
        self.map.contains_key(value)
    }

    pub fn remove<Q: ?Sized + Eq>(&mut self, value: &Q) -> bool {
        self.map.swap_remove(value).is_some()
    }
}

impl<T> FromIterator<T> for HashSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iterable: I) -> HashSet<T> {
        let mut set = HashSet::new();
        set.extend(iterable);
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
