use std::borrow::Borrow;
use excore::hash::Hash;
use exindexmap::IndexMap;

/// `std::collections::HashSet`, a thin wrapper over `IndexMap<T, ()>`.
#[cfg_attr(r2cs_default_keys, r2cs_default_key_equality)]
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

    // the hasher `S` of std is not in C# (the maps hash with FNV-1a): the method is generic for the
    // C# types of the hashers that callers give
    pub fn with_hasher<S>(_hasher: S) -> HashSet<T> {
        Self::new()
    }

    pub fn with_capacity_and_hasher<S>(capacity: usize, _hasher: S) -> HashSet<T> {
        Self::with_capacity(capacity)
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
}

impl<T: Eq + Hash> HashSet<T> {
    pub fn reserve(&mut self, additional: usize) {
        self.map.reserve(additional);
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

    pub fn contains<Q: ?Sized>(&self, value: &Q) -> bool
    where
        T: Borrow<Q>,
        Q: Hash + Eq,
    {
        self.map.contains_key(value)
    }

    pub fn remove<Q: ?Sized>(&mut self, value: &Q) -> bool
    where
        T: Borrow<Q>,
        Q: Hash + Eq,
    {
        self.map.swap_remove(value).is_some()
    }
}

impl<T: Eq + Hash> FromIterator<T> for HashSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iterable: I) -> HashSet<T> {
        let mut set = HashSet::new();
        set.extend(iterable);
        set
    }
}

impl<T: Eq + Hash> Extend<T> for HashSet<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for value in iter {
            self.insert(value);
        }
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

impl<T: excore::fmt::Debug> excore::fmt::Debug for HashSet<T> {
    // `debug_set` of the real one (without the `{:#?}` form)
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        f.write_str("{")?;
        for (index, item) in self.iter().enumerate() {
            if index != 0 {
                f.write_str(", ")?;
            }
            excore::fmt::Debug::fmt(item, f)?;
        }
        f.write_str("}")
    }
}
