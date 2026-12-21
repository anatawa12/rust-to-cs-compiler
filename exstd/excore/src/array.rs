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
