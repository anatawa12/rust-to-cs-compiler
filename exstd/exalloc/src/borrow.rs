use excore::borrow::Borrow;
use excore::clone::Clone;

pub trait ToOwned {
    type Owned: Borrow<Self>;

    fn to_owned(&self) -> Self::Owned;

    // TODO: C# cannot replace the value behind a reference to a class: hand-written to throw
    #[cfg_attr(r2cs, r2cs_native)]
    fn clone_into(&self, target: &mut Self::Owned) {
        *target = self.to_owned();
    }
}

impl<T: Clone> ToOwned for T {
    type Owned = T;

    fn to_owned(&self) -> T {
        self.clone()
    }
}
