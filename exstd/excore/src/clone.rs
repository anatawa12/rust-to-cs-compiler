pub trait Clone: Sized {
    fn clone(&self) -> Self;

    // TODO: C# cannot replace the value behind a reference to a class: hand-written to throw
    #[cfg_attr(r2cs, r2cs_native)]
    fn clone_from(&mut self, source: &Self) {
        *self = source.clone()
    }
}

// the module of the impls in core
mod impls {
    macro_rules! impl_clone {
        ($($t:ty)*) => {
            $(
                impl super::Clone for $t {
                    fn clone(&self) -> Self {
                        *self
                    }
                }
            )*
        }
    }

    impl_clone! {
        usize u8 u16 u32 u64 u128
        isize i8 i16 i32 i64 i128
        f32 f64
        bool char
    }

    // TODO: `impl Clone for !`: a method returning `!` is void in C#, which the interface does not
    //  allow

    impl<T: ?Sized> super::Clone for &T {
        fn clone(&self) -> Self {
            self
        }
    }
}
