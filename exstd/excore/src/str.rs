use crate::default::Default;

impl Default for &str {
    fn default() -> Self {
        ""
    }
}

// the module of the impls in core
pub mod traits {
    use crate::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
    use crate::option::Option::{self, Some};
    use crate::result::Result;

    pub trait FromStr: Sized {
        type Err;
        fn from_str(s: &str) -> Result<Self, Self::Err>;
    }

    impl PartialEq for str {
        fn eq(&self, other: &str) -> bool {
            str_eq(self, other)
        }
    }

    impl Eq for str {}

    impl PartialOrd for str {
        fn partial_cmp(&self, other: &str) -> Option<Ordering> {
            Some(Ord::cmp(self, other))
        }
    }

    impl Ord for str {
        fn cmp(&self, other: &str) -> Ordering {
            let order = str_cmp(self, other);
            if order < 0 {
                Ordering::Less
            } else if order > 0 {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        }
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn str_eq(_a: &str, _b: &str) -> bool {
        unimplemented!()
    }

    /// The order of the bytes: negative, zero or positive.
    #[cfg_attr(r2cs, r2cs_native)]
    fn str_cmp(_a: &str, _b: &str) -> i32 {
        unimplemented!()
    }
}

impl crate::convert::AsRef<[u8]> for str {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

// `core::str::converts`
pub mod converts {
    use super::error::Utf8Error;
    use super::validations::run_utf8_validation;
    use crate::result::Result::{self, Err, Ok};

    pub fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
        match run_utf8_validation(v) {
            Ok(()) => Ok(from_utf8_unchecked(v)),
            Err(error) => Err(error),
        }
    }

    // `unsafe` in the real core: the caller has checked the bytes
    #[cfg_attr(r2cs, r2cs_native)]
    pub fn from_utf8_unchecked(_v: &[u8]) -> &str {
        unimplemented!()
    }
}

// `core::str::error`
pub mod error {
    use crate::fmt::{Debug, Display, Formatter, Result};
    use crate::option::Option::{self, None, Some};

    // `derive(Copy, Eq, PartialEq, Clone, Debug)` in the real core. `Debug` is written out on the
    // traits of excore (for `Error`), and `Copy` is left out (excore's `Option` is not `Copy`)
    #[derive(Eq, PartialEq, Clone)]
    pub struct Utf8Error {
        pub(super) valid_up_to: usize,
        pub(super) error_len: Option<u8>,
    }

    impl Utf8Error {
        pub fn valid_up_to(&self) -> usize {
            self.valid_up_to
        }

        pub fn error_len(&self) -> Option<usize> {
            match self.error_len {
                Some(len) => Some(len as usize),
                None => None,
            }
        }
    }

    impl Debug for Utf8Error {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.write_str("Utf8Error { valid_up_to: ")?;
            Debug::fmt(&self.valid_up_to, f)?;
            f.write_str(", error_len: ")?;
            match self.error_len {
                Some(len) => {
                    f.write_str("Some(")?;
                    Debug::fmt(&len, f)?;
                    f.write_str(")")?;
                }
                None => f.write_str("None")?,
            }
            f.write_str(" }")
        }
    }

    impl Display for Utf8Error {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            match self.error_len {
                Some(error_len) => {
                    f.write_str("invalid utf-8 sequence of ")?;
                    Display::fmt(&error_len, f)?;
                    f.write_str(" bytes from index ")?;
                }
                None => f.write_str("incomplete utf-8 byte sequence from index ")?,
            }
            Display::fmt(&self.valid_up_to, f)
        }
    }

    impl crate::error::Error for Utf8Error {}
}

// `core::str::validations`
mod validations {
    use super::error::Utf8Error;
    use crate::option::Option::{self, None, Some};
    use crate::result::Result::{self, Err, Ok};

    fn error(valid_up_to: usize, error_len: Option<u8>) -> Result<(), Utf8Error> {
        Err(Utf8Error { valid_up_to, error_len })
    }

    fn is_continuation(byte: u8) -> bool {
        byte & 0xC0 == 0x80
    }

    /// Checks the bytes are UTF-8, as the real one does (without its word-at-a-time fast path):
    /// `error_len` is the length of the invalid sequence, or `None` for a sequence that the end
    /// of the input cuts
    pub(super) fn run_utf8_validation(v: &[u8]) -> Result<(), Utf8Error> {
        let len = v.len();
        let mut index = 0;
        while index < len {
            let first = v[index];
            if first < 0x80 {
                index += 1;
                continue;
            }
            let width = if first & 0xE0 == 0xC0 && first >= 0xC2 {
                2
            } else if first & 0xF0 == 0xE0 {
                3
            } else if first & 0xF8 == 0xF0 && first <= 0xF4 {
                4
            } else {
                return error(index, Some(1));
            };
            if index + 1 >= len {
                return error(index, None);
            }
            let second = v[index + 1];
            let second_ok = match width {
                2 => is_continuation(second),
                3 => match first {
                    0xE0 => (0xA0..=0xBF).contains(&second),
                    0xED => (0x80..=0x9F).contains(&second),
                    _ => is_continuation(second),
                },
                _ => match first {
                    0xF0 => (0x90..=0xBF).contains(&second),
                    0xF4 => (0x80..=0x8F).contains(&second),
                    _ => is_continuation(second),
                },
            };
            if !second_ok {
                return error(index, Some(1));
            }
            let mut offset = 2;
            while offset < width {
                if index + offset >= len {
                    return error(index, None);
                }
                if !is_continuation(v[index + offset]) {
                    return error(index, Some(offset as u8));
                }
                offset += 1;
            }
            index += width;
        }
        Ok(())
    }
}
