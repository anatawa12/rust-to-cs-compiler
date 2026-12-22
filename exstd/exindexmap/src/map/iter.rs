use super::{Bucket, IndexMap};

use core::fmt;
use core::iter::FusedIterator;

// The iterators are classes that implement `IEnumerator` (`NO_TRAIT_FIRST_TYPES` of the
// transpiler), so that `len` and `next_back` stay callable. They hold the remaining entries
// instead of the iterators of `slice` and `vec`, which are erased to `IEnumerator` in C#.

impl<'a, K, V> IntoIterator for &'a IndexMap<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, K, V> IntoIterator for &'a mut IndexMap<K, V> {
    type Item = (&'a K, &'a mut V);
    type IntoIter = IterMut<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<K, V> IntoIterator for IndexMap<K, V> {
    type Item = (K, V);
    type IntoIter = IntoIter<K, V>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter::new(self.entries)
    }
}

/// The remaining entries of a shared iterator.
struct Refs<'a, K, V> {
    entries: &'a [Bucket<K, V>],
}

impl<'a, K, V> Refs<'a, K, V> {
    fn next(&mut self) -> Option<&'a Bucket<K, V>> {
        match self.entries.split_first() {
            Some((first, rest)) => {
                self.entries = rest;
                Some(first)
            }
            None => None,
        }
    }

    fn next_back(&mut self) -> Option<&'a Bucket<K, V>> {
        match self.entries.split_last() {
            Some((last, rest)) => {
                self.entries = rest;
                Some(last)
            }
            None => None,
        }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn copy(&self) -> Self {
        Refs {
            entries: self.entries,
        }
    }
}

/// The remaining entries of a mutable iterator.
struct RefMuts<'a, K, V> {
    entries: &'a mut [Bucket<K, V>],
}

impl<'a, K, V> RefMuts<'a, K, V> {
    fn next(&mut self) -> Option<&'a mut Bucket<K, V>> {
        let entries = core::mem::replace(&mut self.entries, &mut []);
        match entries.split_first_mut() {
            Some((first, rest)) => {
                self.entries = rest;
                Some(first)
            }
            None => None,
        }
    }

    fn next_back(&mut self) -> Option<&'a mut Bucket<K, V>> {
        let entries = core::mem::replace(&mut self.entries, &mut []);
        match entries.split_last_mut() {
            Some((last, rest)) => {
                self.entries = rest;
                Some(last)
            }
            None => None,
        }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn refs(&self) -> Refs<'_, K, V> {
        Refs {
            entries: self.entries,
        }
    }
}

/// The remaining entries of an owning iterator: `entries[start..end]`, taken out by `next`.
#[derive(Clone)]
struct Owned<K, V> {
    entries: Vec<Option<Bucket<K, V>>>,
    start: usize,
    end: usize,
}

impl<K, V> Owned<K, V> {
    fn new(entries: Vec<Bucket<K, V>>) -> Self {
        let end = entries.len();
        Owned {
            entries: entries.into_iter().map(Some).collect(),
            start: 0,
            end,
        }
    }

    fn next(&mut self) -> Option<Bucket<K, V>> {
        if self.start < self.end {
            self.start += 1;
            self.entries[self.start - 1].take()
        } else {
            None
        }
    }

    fn next_back(&mut self) -> Option<Bucket<K, V>> {
        if self.start < self.end {
            self.end -= 1;
            self.entries[self.end].take()
        } else {
            None
        }
    }

    fn len(&self) -> usize {
        self.end - self.start
    }

    fn refs(&self) -> impl Iterator<Item = &Bucket<K, V>> {
        self.entries[self.start..self.end].iter().flatten()
    }
}

macro_rules! iterator_impls {
    ($name:ident <$($lt:lifetime,)? K, V>, $item:ty, |$b:ident| $map:expr) => {
        impl<$($lt,)? K, V> Iterator for $name<$($lt,)? K, V> {
            type Item = $item;

            fn next(&mut self) -> Option<Self::Item> {
                match self.iter.next() {
                    Some($b) => Some($map),
                    None => None,
                }
            }

            fn size_hint(&self) -> (usize, Option<usize>) {
                let len = self.iter.len();
                (len, Some(len))
            }
        }

        impl<$($lt,)? K, V> DoubleEndedIterator for $name<$($lt,)? K, V> {
            fn next_back(&mut self) -> Option<Self::Item> {
                match self.iter.next_back() {
                    Some($b) => Some($map),
                    None => None,
                }
            }
        }

        impl<$($lt,)? K, V> ExactSizeIterator for $name<$($lt,)? K, V> {
            fn len(&self) -> usize {
                self.iter.len()
            }
        }

        impl<$($lt,)? K, V> FusedIterator for $name<$($lt,)? K, V> {}
    };
}

/// An iterator over the entries of an [`IndexMap`].
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct Iter<'a, K, V> {
    iter: Refs<'a, K, V>,
}

impl<'a, K, V> Iter<'a, K, V> {
    pub(super) fn new(entries: &'a [Bucket<K, V>]) -> Self {
        Self {
            iter: Refs { entries },
        }
    }
}

iterator_impls!(Iter<'a, K, V>, (&'a K, &'a V), |b| (&b.key, &b.value));

impl<K, V> Clone for Iter<'_, K, V> {
    fn clone(&self) -> Self {
        Iter {
            iter: self.iter.copy(),
        }
    }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Iter<'_, K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.clone()).finish()
    }
}

impl<K, V> Default for Iter<'_, K, V> {
    fn default() -> Self {
        Self {
            iter: Refs { entries: &[] },
        }
    }
}

/// A mutable iterator over the entries of an [`IndexMap`].
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct IterMut<'a, K, V> {
    iter: RefMuts<'a, K, V>,
}

impl<'a, K, V> IterMut<'a, K, V> {
    pub(super) fn new(entries: &'a mut [Bucket<K, V>]) -> Self {
        Self {
            iter: RefMuts { entries },
        }
    }
}

iterator_impls!(IterMut<'a, K, V>, (&'a K, &'a mut V), |b| (&b.key, &mut b.value));

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for IterMut<'_, K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let iter = Iter {
            iter: self.iter.refs(),
        };
        f.debug_list().entries(iter).finish()
    }
}

impl<K, V> Default for IterMut<'_, K, V> {
    fn default() -> Self {
        Self {
            iter: RefMuts { entries: &mut [] },
        }
    }
}

/// An owning iterator over the entries of an [`IndexMap`].
#[derive(Clone)]
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct IntoIter<K, V> {
    iter: Owned<K, V>,
}

impl<K, V> IntoIter<K, V> {
    pub(super) fn new(entries: Vec<Bucket<K, V>>) -> Self {
        Self {
            iter: Owned::new(entries),
        }
    }
}

iterator_impls!(IntoIter<K, V>, (K, V), |b| (b.key, b.value));

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for IntoIter<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let iter = self.iter.refs().map(|b| (&b.key, &b.value));
        f.debug_list().entries(iter).finish()
    }
}

impl<K, V> Default for IntoIter<K, V> {
    fn default() -> Self {
        Self {
            iter: Owned::new(Vec::new()),
        }
    }
}

/// An iterator over the keys of an [`IndexMap`].
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct Keys<'a, K, V> {
    iter: Refs<'a, K, V>,
}

impl<'a, K, V> Keys<'a, K, V> {
    pub(super) fn new(entries: &'a [Bucket<K, V>]) -> Self {
        Self {
            iter: Refs { entries },
        }
    }
}

iterator_impls!(Keys<'a, K, V>, &'a K, |b| &b.key);

impl<K, V> Clone for Keys<'_, K, V> {
    fn clone(&self) -> Self {
        Keys {
            iter: self.iter.copy(),
        }
    }
}

impl<K: fmt::Debug, V> fmt::Debug for Keys<'_, K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.clone()).finish()
    }
}

impl<K, V> Default for Keys<'_, K, V> {
    fn default() -> Self {
        Self {
            iter: Refs { entries: &[] },
        }
    }
}

/// An owning iterator over the keys of an [`IndexMap`].
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct IntoKeys<K, V> {
    iter: Owned<K, V>,
}

impl<K, V> IntoKeys<K, V> {
    pub(super) fn new(entries: Vec<Bucket<K, V>>) -> Self {
        Self {
            iter: Owned::new(entries),
        }
    }
}

iterator_impls!(IntoKeys<K, V>, K, |b| b.key);

impl<K: fmt::Debug, V> fmt::Debug for IntoKeys<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let iter = self.iter.refs().map(|b| &b.key);
        f.debug_list().entries(iter).finish()
    }
}

impl<K, V> Default for IntoKeys<K, V> {
    fn default() -> Self {
        Self {
            iter: Owned::new(Vec::new()),
        }
    }
}

/// An iterator over the values of an [`IndexMap`].
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct Values<'a, K, V> {
    iter: Refs<'a, K, V>,
}

impl<'a, K, V> Values<'a, K, V> {
    pub(super) fn new(entries: &'a [Bucket<K, V>]) -> Self {
        Self {
            iter: Refs { entries },
        }
    }
}

iterator_impls!(Values<'a, K, V>, &'a V, |b| &b.value);

impl<K, V> Clone for Values<'_, K, V> {
    fn clone(&self) -> Self {
        Values {
            iter: self.iter.copy(),
        }
    }
}

impl<K, V: fmt::Debug> fmt::Debug for Values<'_, K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.clone()).finish()
    }
}

impl<K, V> Default for Values<'_, K, V> {
    fn default() -> Self {
        Self {
            iter: Refs { entries: &[] },
        }
    }
}

/// A mutable iterator over the values of an [`IndexMap`].
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct ValuesMut<'a, K, V> {
    iter: RefMuts<'a, K, V>,
}

impl<'a, K, V> ValuesMut<'a, K, V> {
    pub(super) fn new(entries: &'a mut [Bucket<K, V>]) -> Self {
        Self {
            iter: RefMuts { entries },
        }
    }
}

iterator_impls!(ValuesMut<'a, K, V>, &'a mut V, |b| &mut b.value);

impl<K, V: fmt::Debug> fmt::Debug for ValuesMut<'_, K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let iter = Values {
            iter: self.iter.refs(),
        };
        f.debug_list().entries(iter).finish()
    }
}

impl<K, V> Default for ValuesMut<'_, K, V> {
    fn default() -> Self {
        Self {
            iter: RefMuts { entries: &mut [] },
        }
    }
}

/// An owning iterator over the values of an [`IndexMap`].
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct IntoValues<K, V> {
    iter: Owned<K, V>,
}

impl<K, V> IntoValues<K, V> {
    pub(super) fn new(entries: Vec<Bucket<K, V>>) -> Self {
        Self {
            iter: Owned::new(entries),
        }
    }
}

iterator_impls!(IntoValues<K, V>, V, |b| b.value);

impl<K, V: fmt::Debug> fmt::Debug for IntoValues<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let iter = self.iter.refs().map(|b| &b.value);
        f.debug_list().entries(iter).finish()
    }
}

impl<K, V> Default for IntoValues<K, V> {
    fn default() -> Self {
        Self {
            iter: Owned::new(Vec::new()),
        }
    }
}
