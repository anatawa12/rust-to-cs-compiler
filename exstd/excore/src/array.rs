// the module of the impls in core
mod equality {
    use crate::cmp::{Eq, PartialEq};

    impl<T, U, const N: usize> PartialEq<[U; N]> for [T; N]
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &[U; N]) -> bool {
            let (lhs, rhs): (&[T], &[U]) = (self, other);
            PartialEq::eq(lhs, rhs)
        }
    }

    impl<T, U, const N: usize> PartialEq<[U]> for [T; N]
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &[U]) -> bool {
            let lhs: &[T] = self;
            PartialEq::eq(lhs, other)
        }
    }

    impl<T, U, const N: usize> PartialEq<[U; N]> for [T]
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &[U; N]) -> bool {
            let rhs: &[U] = other;
            PartialEq::eq(self, rhs)
        }
    }

    impl<T: Eq, const N: usize> Eq for [T; N] {}
}

impl<T: crate::hash::Hash, const N: usize> crate::hash::Hash for [T; N] {
    fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
        let slice: &[T] = self;
        crate::hash::Hash::hash(slice, state)
    }
}

impl<T, const N: usize> crate::borrow::Borrow<[T]> for [T; N] {
    fn borrow(&self) -> &[T] {
        self
    }
}
