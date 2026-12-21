//! The `FromStr` impls of the integers. The parser is hand-written (`Core/UnsignedInt.cs`).

use crate::option::Option::{self, None, Some};
use crate::result::Result::{self, Err, Ok};
use crate::str::traits::FromStr;
use error::ParseIntError;

pub mod error {
    // TODO: the kind of the error
    pub struct ParseIntError;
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
