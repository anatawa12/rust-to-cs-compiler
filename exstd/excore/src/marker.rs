pub trait Send {}
pub trait Sync {}
pub trait Unpin {}
pub trait Copy: Clone {}

macro_rules! impl_copy {
    ($($t:ty)*) => {
        $(
            impl Copy for $t {}
        )*
    }
}

impl_copy! {
    usize u8 u16 u32 u64 u128
    isize i8 i16 i32 i64 i128
    f32 f64
    bool char
}

// TODO: `impl Copy for !`, with `impl Clone for !`

impl<T: ?Sized> Copy for &T {}
