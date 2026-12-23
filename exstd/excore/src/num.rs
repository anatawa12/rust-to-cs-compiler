//! The `FromStr` impls of the integers. The parser is hand-written (`Core/UnsignedInt.cs`).

use crate::option::Option::{self, None, Some};
use crate::result::Result::{self, Err, Ok};
use crate::str::traits::FromStr;
use error::ParseIntError;

/// The category of a floating-point number (`f64::classify`, hand-written in `Core/Float.cs`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum FpCategory {
    Nan,
    Infinite,
    Zero,
    Subnormal,
    Normal,
}

pub mod error {
    // TODO: the kind of the error
    pub struct ParseIntError;

    /// The error of the `TryFrom` impls between the integers (`convert::num`).
    pub struct TryFromIntError(pub(crate) ());

    impl crate::fmt::Debug for TryFromIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.write_str("TryFromIntError(())")
        }
    }

    impl crate::fmt::Display for TryFromIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.write_str("out of range integral type conversion attempted")
        }
    }
}

macro_rules! unsigned_from_str_impls {
    ($($t:ident $max:literal)*) => {
        $(
            impl FromStr for $t {
                type Err = ParseIntError;
                fn from_str(src: &str) -> Result<$t, ParseIntError> {
                    match parse_unsigned(src, $max) {
                        Some(value) => Ok(value as $t),
                        None => Err(ParseIntError),
                    }
                }
            }
        )*
    };
}

// TODO: the signed integers
unsigned_from_str_impls! {
    u8 0xFF
    u16 0xFFFF
    u32 0xFFFF_FFFF
    u64 0xFFFF_FFFF_FFFF_FFFF
    // TODO: 32-bit targets
    usize 0xFFFF_FFFF_FFFF_FFFF
}

/// Parses an unsigned integer up to `max`: an optional leading `+` followed by one or more ASCII
/// digits.
#[cfg_attr(r2cs, r2cs_native)]
fn parse_unsigned(_src: &str, _max: u64) -> Option<u64> {
    None
}

macro_rules! wide_from_str_impls {
    ($($t:ident $parse:ident)*) => {
        $(
            impl FromStr for $t {
                type Err = ParseIntError;
                fn from_str(src: &str) -> Result<$t, ParseIntError> {
                    match $parse(src) {
                        Some(value) => Ok(value),
                        None => Err(ParseIntError),
                    }
                }
            }
        )*
    };
}

wide_from_str_impls! {
    i128 parse_i128
    u128 parse_u128
}

/// An optional sign (`-` only for `i128`) followed by one or more ASCII digits, in the range.
#[cfg_attr(r2cs, r2cs_native)]
fn parse_i128(_src: &str) -> Option<i128> {
    None
}

#[cfg_attr(r2cs, r2cs_native)]
fn parse_u128(_src: &str) -> Option<u128> {
    None
}

/// The inherent methods of the floating-point numbers (`f64::is_nan`, ...). `to_bits` and the
/// constants are hand-written (`Core/Float.cs`).
#[cfg_attr(r2cs, r2cs_inherent)]
pub trait Float: Sized {
    fn is_nan(self) -> bool;
    fn is_infinite(self) -> bool;
    fn is_finite(self) -> bool;
    fn is_sign_positive(self) -> bool;
    fn is_sign_negative(self) -> bool;
    fn copysign(self, sign: Self) -> Self;
    fn classify(self) -> FpCategory;
}

macro_rules! float_impl {
    ($ty:ty, $sign_bit:expr) => {
        impl Float for $ty {
            #[allow(clippy::eq_op)]
            fn is_nan(self) -> bool {
                self != self
            }

            fn is_infinite(self) -> bool {
                self == <$ty>::INFINITY || self == <$ty>::NEG_INFINITY
            }

            fn is_finite(self) -> bool {
                !Float::is_nan(self) && !Float::is_infinite(self)
            }

            fn is_sign_positive(self) -> bool {
                self.to_bits() & $sign_bit == 0
            }

            fn is_sign_negative(self) -> bool {
                !Float::is_sign_positive(self)
            }

            fn copysign(self, sign: Self) -> Self {
                if Float::is_sign_positive(sign) == Float::is_sign_positive(self) { self } else { -self }
            }

            fn classify(self) -> FpCategory {
                if Float::is_nan(self) {
                    FpCategory::Nan
                } else if Float::is_infinite(self) {
                    FpCategory::Infinite
                } else if self == 0.0 {
                    FpCategory::Zero
                } else if (if self < 0.0 { -self } else { self }) < <$ty>::MIN_POSITIVE {
                    FpCategory::Subnormal
                } else {
                    FpCategory::Normal
                }
            }
        }
    };
}

float_impl!(f32, 0x8000_0000u32);
float_impl!(f64, 0x8000_0000_0000_0000u64);

/// The inherent methods of `u8`.
#[cfg_attr(r2cs, r2cs_inherent)]
pub trait U8 {
    fn is_ascii_digit(&self) -> bool;
    fn is_ascii_alphabetic(&self) -> bool;
    fn is_ascii_alphanumeric(&self) -> bool;
}

impl U8 for u8 {
    fn is_ascii_digit(&self) -> bool {
        b'0' <= *self && *self <= b'9'
    }

    fn is_ascii_alphabetic(&self) -> bool {
        (b'a' <= *self && *self <= b'z') || (b'A' <= *self && *self <= b'Z')
    }

    fn is_ascii_alphanumeric(&self) -> bool {
        self.is_ascii_digit() || self.is_ascii_alphabetic()
    }
}

/// The inherent methods of `u32`.
#[cfg_attr(r2cs, r2cs_inherent)]
pub trait U32 {
    fn checked_ilog10(self) -> Option<u32>;
}

impl U32 for u32 {
    fn checked_ilog10(self) -> Option<u32> {
        if self == 0 {
            return None;
        }
        let mut value = self;
        let mut log = 0;
        while value >= 10 {
            value /= 10;
            log += 1;
        }
        Some(log)
    }
}
