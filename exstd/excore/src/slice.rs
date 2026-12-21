// the module of the impls in core
mod cmp {
    use crate::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
    use crate::option::Option::{self, Some};

    // the methods of the traits are called by the paths: the operators are of the traits of core
    impl<T, U> PartialEq<[U]> for [T]
    where
        T: PartialEq<U>,
    {
        fn eq(&self, other: &[U]) -> bool {
            if self.len() != other.len() {
                return false;
            }
            let mut i = 0;
            while i < self.len() {
                if PartialEq::ne(&self[i], &other[i]) {
                    return false;
                }
                i += 1;
            }
            true
        }
    }

    impl<T: Eq> Eq for [T] {}

    impl<T: PartialOrd> PartialOrd for [T] {
        fn partial_cmp(&self, other: &[T]) -> Option<Ordering> {
            let len = if self.len() < other.len() { self.len() } else { other.len() };
            let mut i = 0;
            while i < len {
                let order = PartialOrd::partial_cmp(&self[i], &other[i]);
                if !matches!(order, Some(Ordering::Equal)) {
                    return order;
                }
                i += 1;
            }
            PartialOrd::partial_cmp(&self.len(), &other.len())
        }
    }

    impl<T: Ord> Ord for [T] {
        fn cmp(&self, other: &[T]) -> Ordering {
            let len = if self.len() < other.len() { self.len() } else { other.len() };
            let mut i = 0;
            while i < len {
                let order = Ord::cmp(&self[i], &other[i]);
                if !order.is_eq() {
                    return order;
                }
                i += 1;
            }
            Ord::cmp(&self.len(), &other.len())
        }
    }
}
