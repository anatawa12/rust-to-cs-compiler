//! The lossless `From` impls between the numbers, as the real core's, and the `TryFrom` impls
//! between the integers that exserde_json uses (`i128` / `u128` to the narrower integers). The
//! range checks are hand-written (`Core/UnsignedInt.cs`).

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

try_from_i128_impls! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize }
try_from_u128_impls! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize }

#[cfg_attr(r2cs, r2cs_native)]
fn i128_in_range(_value: i128, _min: i128, _max: i128) -> bool {
    false
}

#[cfg_attr(r2cs, r2cs_native)]
fn u128_at_most(_value: u128, _max: u128) -> bool {
    false
}
