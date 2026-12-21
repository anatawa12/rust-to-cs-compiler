// the module of the impls in alloc
use crate::vec::Vec;
use excore::borrow::Borrow;

impl<T> Borrow<[T]> for Vec<T> {
    fn borrow(&self) -> &[T] {
        self.as_slice()
    }
}
