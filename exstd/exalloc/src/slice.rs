// the module of the impls in alloc
use crate::vec::Vec;
use excore::borrow::Borrow;

impl<T> Borrow<[T]> for Vec<T> {
    fn borrow(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: excore::clone::Clone> crate::borrow::ToOwned for [T] {
    type Owned = Vec<T>;

    fn to_owned(&self) -> Vec<T> {
        let mut vec = Vec::<T>::new();
        for item in self {
            vec.push(excore::clone::Clone::clone(item));
        }
        vec
    }
}
