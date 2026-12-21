/// `core::iter::FromIterator`. Same module path as core, so implementations name the same C# interface.
pub trait FromIterator<T>: Sized {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self;
}

/// `core::iter::Extend`, without the unstable methods.
pub trait Extend<A> {
    fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T);
}
