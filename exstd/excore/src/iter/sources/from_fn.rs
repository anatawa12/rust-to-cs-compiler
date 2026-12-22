extern crate alloc;

use crate::option::Option;
use alloc::boxed::Box;

/// `core::iter::from_fn`: an iterator that calls `f` for each item
pub fn from_fn<'a, T, F: FnMut() -> Option<T> + 'a>(f: F) -> FromFn<'a, T> {
    FromFn(Box::new(f))
}

// The real one is `FromFn<F>`. Here the closure is boxed and the item type is the parameter: the
// C# class implements `IEnumerator<T>` (the struct is erased to that outside), and an impl over
// `F: FnMut` would be one over the erased `Func`
pub struct FromFn<'a, T>(Box<dyn FnMut() -> Option<T> + 'a>);

impl<'a, T> Iterator for FromFn<'a, T> {
    type Item = T;

    fn next(&mut self) -> core::option::Option<T> {
        match (self.0)() {
            Option::Some(value) => core::option::Option::Some(value),
            Option::None => core::option::Option::None,
        }
    }
}
