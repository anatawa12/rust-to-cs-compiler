use super::{Bucket, IndexMap};

use core::iter::FusedIterator;
use core::slice;
use std::vec;

// The types are here only for the names of indexmap and the types of the Rust code: in C# the
// iterators are the `IEnumerator` that the methods of `IndexMap` make (`IterEntries`).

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
        self.into_entries()
    }
}

macro_rules! iterator {
    ($(#[$doc:meta])* $name:ident <$($lt:lifetime,)? K, V>, $inner:ty, $item:ty, |$b:ident| $map:expr) => {
        $(#[$doc])*
        #[cfg_attr(r2cs, r2cs_skip)]
        pub struct $name<$($lt,)? K, V> {
            iter: $inner,
        }

        #[cfg_attr(r2cs, r2cs_skip)]
        impl<$($lt,)? K, V> $name<$($lt,)? K, V> {
            pub(super) fn new(iter: $inner) -> Self {
                Self { iter }
            }
        }

        impl<$($lt,)? K, V> Iterator for $name<$($lt,)? K, V> {
            type Item = $item;

            fn next(&mut self) -> Option<Self::Item> {
                self.iter.next().map(|$b| $map)
            }

            fn size_hint(&self) -> (usize, Option<usize>) {
                self.iter.size_hint()
            }
        }

        impl<$($lt,)? K, V> DoubleEndedIterator for $name<$($lt,)? K, V> {
            fn next_back(&mut self) -> Option<Self::Item> {
                self.iter.next_back().map(|$b| $map)
            }
        }

        impl<$($lt,)? K, V> ExactSizeIterator for $name<$($lt,)? K, V> {}

        impl<$($lt,)? K, V> FusedIterator for $name<$($lt,)? K, V> {}
    };
}

iterator!(
    /// An iterator over the entries of an [`IndexMap`].
    Iter<'a, K, V>, slice::Iter<'a, Bucket<K, V>>, (&'a K, &'a V), |b| (&b.key, &b.value)
);
iterator!(
    /// A mutable iterator over the entries of an [`IndexMap`].
    IterMut<'a, K, V>, slice::IterMut<'a, Bucket<K, V>>, (&'a K, &'a mut V), |b| (&b.key, &mut b.value)
);
iterator!(
    /// An owning iterator over the entries of an [`IndexMap`].
    IntoIter<K, V>, vec::IntoIter<Bucket<K, V>>, (K, V), |b| (b.key, b.value)
);
iterator!(
    /// An iterator over the keys of an [`IndexMap`].
    Keys<'a, K, V>, slice::Iter<'a, Bucket<K, V>>, &'a K, |b| &b.key
);
iterator!(
    /// An owning iterator over the keys of an [`IndexMap`].
    IntoKeys<K, V>, vec::IntoIter<Bucket<K, V>>, K, |b| b.key
);
iterator!(
    /// An iterator over the values of an [`IndexMap`].
    Values<'a, K, V>, slice::Iter<'a, Bucket<K, V>>, &'a V, |b| &b.value
);
iterator!(
    /// A mutable iterator over the values of an [`IndexMap`].
    ValuesMut<'a, K, V>, slice::IterMut<'a, Bucket<K, V>>, &'a mut V, |b| &mut b.value
);
iterator!(
    /// An owning iterator over the values of an [`IndexMap`].
    IntoValues<K, V>, vec::IntoIter<Bucket<K, V>>, V, |b| b.value
);
