pub trait Default: Sized {
    fn default() -> Self;
}

macro_rules! default_impls {
    ($($t:ty => $v:expr),* $(,)?) => {
        $(
            impl Default for $t {
                fn default() -> $t {
                    $v
                }
            }
        )*
    };
}

// TODO: `impl Default for ()`: the method returning `()` is `void` in C#, which does not implement
//  the method of the interface returning `P_Self`
default_impls! {
    bool => false,
    char => '\0',
    usize => 0, u8 => 0, u16 => 0, u32 => 0, u64 => 0,
    isize => 0, i8 => 0, i16 => 0, i32 => 0, i64 => 0,
    f32 => 0.0, f64 => 0.0,
}
