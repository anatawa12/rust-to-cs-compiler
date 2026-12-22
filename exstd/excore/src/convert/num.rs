//! The lossless `From` impls between the numbers, as the real core's, and the `TryFrom` impls
//! between the integers, in the modules of the real core's (`ptr_try_from_impls` for `usize` and
//! `isize`, of 64 bits). The ones from `i128` / `u128` have hand-written range checks
//! (`Core/UnsignedInt.cs`). TODO: the ones to `i128` / `u128`, and between them.

use super::{From, TryFrom};
use crate::num::error::TryFromIntError;
use crate::result::Result::{self, Err, Ok};

macro_rules! from_impls {
    ($($from:ident => $($to:ident)*;)*) => {
        $($(
            impl From<$from> for $to {
                fn from(value: $from) -> $to {
                    value as $to
                }
            }
        )*)*
    };
}

from_impls! {
    u8 => u16 u32 u64 u128 usize i16 i32 i64 i128 isize f32 f64;
    u16 => u32 u64 u128 usize i32 i64 i128 f32 f64;
    u32 => u64 u128 i64 i128 f64;
    u64 => u128 i128;
    i8 => i16 i32 i64 i128 isize f32 f64;
    i16 => i32 i64 i128 isize f32 f64;
    i32 => i64 i128 f64;
    i64 => i128;
    f32 => f64;
}

macro_rules! try_from_i128_impls {
    ($($t:ident)*) => {
        $(
            impl TryFrom<i128> for $t {
                type Error = TryFromIntError;
                fn try_from(value: i128) -> Result<$t, TryFromIntError> {
                    if i128_in_range(value, $t::MIN as i128, $t::MAX as i128) {
                        Ok(value as $t)
                    } else {
                        Err(TryFromIntError(()))
                    }
                }
            }
        )*
    };
}

macro_rules! try_from_u128_impls {
    ($($t:ident)*) => {
        $(
            impl TryFrom<u128> for $t {
                type Error = TryFromIntError;
                fn try_from(value: u128) -> Result<$t, TryFromIntError> {
                    if u128_at_most(value, $t::MAX as u128) {
                        Ok(value as $t)
                    } else {
                        Err(TryFromIntError(()))
                    }
                }
            }
        )*
    };
}

try_from_i128_impls! { i8 i16 i32 i64 u8 u16 u32 u64 }
try_from_u128_impls! { i8 i16 i32 i64 u8 u16 u32 u64 }

/// `TryFrom` between the integers of at most 64 bits: the value is in the range of the target if it
/// is the same after the round trip, and has the same sign.
macro_rules! try_from_int_impls {
    ($($from:ident => $($to:ident)*;)*) => {
        $($(
            impl TryFrom<$from> for $to {
                type Error = TryFromIntError;
                #[allow(unused_comparisons)]
                fn try_from(value: $from) -> Result<$to, TryFromIntError> {
                    let narrowed = value as $to;
                    if narrowed as $from == value && (narrowed < 0) == (value < 0) {
                        Ok(narrowed)
                    } else {
                        Err(TryFromIntError(()))
                    }
                }
            }
        )*)*
    };
}

try_from_int_impls! {
    u16 => u8 i8 i16;
    u32 => u8 u16 i8 i16 i32;
    u64 => u8 u16 u32 i8 i16 i32 i64;
    u8 => i8;
    i16 => i8 u8 u16 u32 u64;
    i32 => i8 i16 u8 u16 u32 u64;
    i64 => i8 i16 i32 u8 u16 u32 u64;
    i8 => u8 u16 u32 u64;
    usize => isize;
    isize => usize;
}

// the ones of `usize` and `isize` of 64 bits
mod ptr_try_from_impls {
    use super::{i128_in_range, u128_at_most};
    use crate::convert::TryFrom;
    use crate::num::error::TryFromIntError;
    use crate::result::Result::{self, Err, Ok};

    try_from_int_impls! {
        usize => u8 u16 u32 u64 i8 i16 i32 i64;
        isize => u8 u16 u32 u64 i8 i16 i32 i64;
        u32 => usize isize;
        u64 => usize isize;
        i8 => usize;
        i16 => usize;
        i32 => usize isize;
        i64 => usize isize;
        u16 => isize;
    }

    try_from_i128_impls! { isize usize }
    try_from_u128_impls! { isize usize }
}

#[cfg_attr(r2cs, r2cs_native)]
pub(super) fn i128_in_range(_value: i128, _min: i128, _max: i128) -> bool {
    false
}

#[cfg_attr(r2cs, r2cs_native)]
pub(super) fn u128_at_most(_value: u128, _max: u128) -> bool {
    false
}
