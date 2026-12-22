pub struct Vec<T> {
    #[cfg(not(r2cs))]
    _field: std::vec::Vec<T>,
}

/// native methods
impl<T> Vec<T> {
    #[cfg_attr(r2cs, r2cs_native)]
    pub fn new() -> Vec<T> {
        Self {
            _field: std::vec::Vec::new(),
        }
    }

    #[cfg_attr(r2cs, r2cs_native)]
    pub fn len(&self) -> usize {
        self._field.len()
    }

    #[cfg_attr(r2cs, r2cs_native)]
    pub fn push(&mut self, value: T) {
        self._field.push(value)
    }

    #[cfg_attr(r2cs, r2cs_native)]
    pub fn as_slice(&self) -> &[T] {
        self._field.as_slice()
    }
}

impl<T> Default for Vec<T> {
    fn default() -> Vec<T> {
        Vec::<T>::new()
    }
}

impl<T: Clone> Clone for Vec<T> {
    fn clone(&self) -> Self {
        let mut result = Self::new();
        for item in self.as_slice() {
            result.push(T::clone(item));
        }
        result
    }
}

impl<T: Eq> Eq for Vec<T> {}

impl<T: PartialOrd> PartialOrd for Vec<T> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        let (lhs, rhs): (&[T], &[T]) = (self.as_slice(), other.as_slice());
        PartialOrd::partial_cmp(lhs, rhs)
    }
}

impl<T: Ord> Ord for Vec<T> {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        let (lhs, rhs): (&[T], &[T]) = (self.as_slice(), other.as_slice());
        Ord::cmp(lhs, rhs)
    }
}

// the module of the impls in alloc (`__impl_slice_eq1!`)
mod partial_eq {
    use super::Vec;

    impl<T, U> PartialEq<Vec<U>> for Vec<T>
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &Vec<U>) -> bool {
            let (lhs, rhs): (&[T], &[U]) = (self.as_slice(), other.as_slice());
            lhs == rhs
        }
    }

    impl<T, U> PartialEq<&[U]> for Vec<T>
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &&[U]) -> bool {
            let lhs: &[T] = self.as_slice();
            lhs == *other
        }
    }

    impl<T, U> PartialEq<[U]> for Vec<T>
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &[U]) -> bool {
            let lhs: &[T] = self.as_slice();
            lhs == other
        }
    }

    impl<T, U, const N: usize> PartialEq<[U; N]> for Vec<T>
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &[U; N]) -> bool {
            let (lhs, rhs): (&[T], &[U]) = (self.as_slice(), other.as_slice());
            lhs == rhs
        }
    }

    impl<T, U, const N: usize> PartialEq<&[U; N]> for Vec<T>
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &&[U; N]) -> bool {
            let (lhs, rhs): (&[T], &[U]) = (self.as_slice(), other.as_slice());
            lhs == rhs
        }
    }

    impl<T, U> PartialEq<Vec<U>> for &[T]
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &Vec<U>) -> bool {
            let rhs: &[U] = other.as_slice();
            *self == rhs
        }
    }

    impl<T, U> PartialEq<Vec<U>> for [T]
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &Vec<U>) -> bool {
            let rhs: &[U] = other.as_slice();
            self == rhs
        }
    }
}

impl<T: Clone> From<&[T]> for Vec<T> {
    fn from(s: &[T]) -> Vec<T> {
        let mut vec = Vec::<T>::new();
        for value in s.iter() {
            vec.push(value.clone());
        }
        vec
    }
}

impl<T> FromIterator<T> for Vec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {
        let mut result = Vec::<T>::new();
        for item in iter {
            result.push(item);
        }
        result
    }
}

impl<T> Extend<T> for Vec<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for item in iter {
            self.push(item);
        }
    }
}

impl<T: excore::hash::Hash> excore::hash::Hash for Vec<T> {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        let slice: &[T] = self.as_slice();
        excore::hash::Hash::hash(slice, state)
    }
}

impl<T: excore::fmt::Debug> excore::fmt::Debug for Vec<T> {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        <[T] as excore::fmt::Debug>::fmt(self.as_slice(), f)
    }
}

impl<T> excore::convert::AsRef<[T]> for Vec<T> {
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T> excore::convert::AsRef<Vec<T>> for Vec<T> {
    fn as_ref(&self) -> &Vec<T> {
        self
    }
}
