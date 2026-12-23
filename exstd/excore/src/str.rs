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

/// The inherent methods of `str` (`r2cs_inherent`), one trait for each type of pattern, as the
/// C# overloads (`m_Split(Rune)`, `m_Split(RustStr)`). The patterns of arrays of chars and of
/// closures are hand-written (`Core/RustStr.cs`).
pub mod methods {
    use super::converts::from_utf8_unchecked;
    use crate::option::Option::{self, None, Some};

    /// The UTF-8 of a char, in the first `len` bytes.
    pub struct Utf8Char {
        bytes: [u8; 4],
        len: usize,
    }

    impl Utf8Char {
        pub fn new(c: char) -> Utf8Char {
            let c = c as u32;
            if c < 0x80 {
                Utf8Char { bytes: [c as u8, 0, 0, 0], len: 1 }
            } else if c < 0x800 {
                Utf8Char { bytes: [(0xC0 | (c >> 6)) as u8, (0x80 | (c & 0x3F)) as u8, 0, 0], len: 2 }
            } else if c < 0x10000 {
                Utf8Char {
                    bytes: [
                        (0xE0 | (c >> 12)) as u8,
                        (0x80 | ((c >> 6) & 0x3F)) as u8,
                        (0x80 | (c & 0x3F)) as u8,
                        0,
                    ],
                    len: 3,
                }
            } else {
                Utf8Char {
                    bytes: [
                        (0xF0 | (c >> 18)) as u8,
                        (0x80 | ((c >> 12) & 0x3F)) as u8,
                        (0x80 | ((c >> 6) & 0x3F)) as u8,
                        (0x80 | (c & 0x3F)) as u8,
                    ],
                    len: 4,
                }
            }
        }

        pub fn as_bytes(&self) -> &[u8] {
            &self.bytes[..self.len]
        }
    }

    fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0;
        while i < a.len() {
            if a[i] != b[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    /// The first index of `needle` in `hay` from `from`.
    fn find_bytes(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
        if needle.len() > hay.len() {
            return None;
        }
        let mut i = from;
        while i + needle.len() <= hay.len() {
            if bytes_eq(&hay[i..i + needle.len()], needle) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// The last index of `needle` in `hay`.
    fn rfind_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
        if needle.len() > hay.len() {
            return None;
        }
        let mut i = hay.len() - needle.len() + 1;
        while i > 0 {
            i -= 1;
            if bytes_eq(&hay[i..i + needle.len()], needle) {
                return Some(i);
            }
        }
        None
    }

    fn sub(s: &str, start: usize, end: usize) -> &str {
        from_utf8_unchecked(&s.as_bytes()[start..end])
    }

    fn split_once_bytes<'a>(s: &'a str, sep: &[u8]) -> Option<(&'a str, &'a str)> {
        match find_bytes(s.as_bytes(), sep, 0) {
            Some(index) => Some((sub(s, 0, index), sub(s, index + sep.len(), s.len()))),
            None => None,
        }
    }

    /// The length of the whitespace (`char::is_whitespace`) at the start of the bytes, or 0.
    fn whitespace_at_start(b: &[u8]) -> usize {
        let n = b.len();
        if n >= 1 && (b[0] == 0x20 || (0x09 <= b[0] && b[0] <= 0x0D)) {
            1 // U+0020, U+0009-000D
        } else if n >= 2 && b[0] == 0xC2 && (b[1] == 0x85 || b[1] == 0xA0) {
            2 // U+0085, U+00A0
        } else if n >= 3 && is_whitespace3(b[0], b[1], b[2]) {
            3
        } else {
            0
        }
    }

    /// The length of the whitespace at the end of the bytes, or 0.
    fn whitespace_at_end(b: &[u8]) -> usize {
        let n = b.len();
        if n >= 1 && (b[n - 1] == 0x20 || (0x09 <= b[n - 1] && b[n - 1] <= 0x0D)) {
            1
        } else if n >= 2 && b[n - 2] == 0xC2 && (b[n - 1] == 0x85 || b[n - 1] == 0xA0) {
            2
        } else if n >= 3 && is_whitespace3(b[n - 3], b[n - 2], b[n - 1]) {
            3
        } else {
            0
        }
    }

    /// Whether the three bytes are the UTF-8 of a whitespace: U+1680, U+2000-200A, U+2028,
    /// U+2029, U+202F, U+205F, U+3000.
    fn is_whitespace3(a: u8, b: u8, c: u8) -> bool {
        (a == 0xE1 && b == 0x9A && c == 0x80)
            || (a == 0xE2 && b == 0x80 && ((0x80 <= c && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF))
            || (a == 0xE2 && b == 0x81 && c == 0x9F)
            || (a == 0xE3 && b == 0x80 && c == 0x80)
    }

    /// `str::split`: the parts between the separators.
    pub struct Split<'a> {
        rest: Option<&'a str>,
        separator: Utf8Char,
        separator_str: Option<&'a str>,
    }

    // the real `Iterator` (and `Option`): excore has no `Iterator` trait
    impl<'a> core::iter::Iterator for Split<'a> {
        type Item = &'a str;

        fn next(&mut self) -> core::option::Option<&'a str> {
            match self.next_part() {
                Some(part) => core::option::Option::Some(part),
                None => core::option::Option::None,
            }
        }
    }

    impl<'a> Split<'a> {
        fn next_part(&mut self) -> Option<&'a str> {
            let rest = match self.rest {
                Some(rest) => rest,
                None => return None,
            };
            let separator = match self.separator_str {
                Some(separator) => separator.as_bytes(),
                None => self.separator.as_bytes(),
            };
            match find_bytes(rest.as_bytes(), separator, 0) {
                Some(index) => {
                    self.rest = Some(sub(rest, index + separator.len(), rest.len()));
                    Some(sub(rest, 0, index))
                }
                None => {
                    self.rest = None;
                    Some(rest)
                }
            }
        }
    }

    /// `str::lines`: split at `\n` or `\r\n`, without a last empty line.
    pub struct Lines<'a> {
        rest: &'a str,
    }

    impl<'a> core::iter::Iterator for Lines<'a> {
        type Item = &'a str;

        fn next(&mut self) -> core::option::Option<&'a str> {
            match self.next_line() {
                Some(line) => core::option::Option::Some(line),
                None => core::option::Option::None,
            }
        }
    }

    impl<'a> Lines<'a> {
        fn next_line(&mut self) -> Option<&'a str> {
            let rest = self.rest;
            if rest.is_empty() {
                return None;
            }
            let bytes = rest.as_bytes();
            let (mut end, next) = match find_bytes(bytes, b"\n", 0) {
                Some(index) => (index, index + 1),
                None => (rest.len(), rest.len()),
            };
            // `\r\n` only: a last `\r` without `\n` stays
            if end < rest.len() && end > 0 && bytes[end - 1] == b'\r' {
                end -= 1;
            }
            self.rest = sub(rest, next, rest.len());
            Some(sub(rest, 0, end))
        }
    }

    /// The methods without a pattern.
    #[cfg_attr(r2cs, r2cs_inherent)]
    pub trait Str {
        fn trim(&self) -> &str;
        fn trim_start(&self) -> &str;
        fn lines(&self) -> Lines<'_>;
        fn is_char_boundary(&self, index: usize) -> bool;
    }

    impl Str for str {
        fn trim(&self) -> &str {
            let mut start = 0;
            loop {
                let len = whitespace_at_start(&self.as_bytes()[start..]);
                if len == 0 {
                    break;
                }
                start += len;
            }
            let mut end = self.len();
            loop {
                let len = whitespace_at_end(&self.as_bytes()[start..end]);
                if len == 0 {
                    break;
                }
                end -= len;
            }
            sub(self, start, end)
        }

        fn trim_start(&self) -> &str {
            let mut start = 0;
            loop {
                let len = whitespace_at_start(&self.as_bytes()[start..]);
                if len == 0 {
                    break;
                }
                start += len;
            }
            sub(self, start, self.len())
        }

        fn lines(&self) -> Lines<'_> {
            Lines { rest: self }
        }

        fn is_char_boundary(&self, index: usize) -> bool {
            // not a continuation byte (0b10xx_xxxx)
            index == 0 || index == self.len() || (index < self.len() && (self.as_bytes()[index] as i8) >= -64)
        }
    }

    /// The methods with a `&str` pattern.
    #[cfg_attr(r2cs, r2cs_inherent)]
    pub trait StrPatternStr {
        fn strip_prefix<'a>(&'a self, prefix: &str) -> Option<&'a str>;
        fn starts_with(&self, prefix: &str) -> bool;
        fn ends_with(&self, suffix: &str) -> bool;
        fn split_once<'a>(&'a self, separator: &str) -> Option<(&'a str, &'a str)>;
        fn split<'a>(&'a self, separator: &'a str) -> Split<'a>;
        fn rfind(&self, pattern: &str) -> Option<usize>;
    }

    impl StrPatternStr for str {
        fn strip_prefix<'a>(&'a self, prefix: &str) -> Option<&'a str> {
            if self.len() >= prefix.len() && bytes_eq(&self.as_bytes()[..prefix.len()], prefix.as_bytes()) {
                Some(sub(self, prefix.len(), self.len()))
            } else {
                None
            }
        }

        fn starts_with(&self, prefix: &str) -> bool {
            self.len() >= prefix.len() && bytes_eq(&self.as_bytes()[..prefix.len()], prefix.as_bytes())
        }

        fn ends_with(&self, suffix: &str) -> bool {
            self.len() >= suffix.len()
                && bytes_eq(&self.as_bytes()[self.len() - suffix.len()..], suffix.as_bytes())
        }

        fn split_once<'a>(&'a self, separator: &str) -> Option<(&'a str, &'a str)> {
            split_once_bytes(self, separator.as_bytes())
        }

        fn split<'a>(&'a self, separator: &'a str) -> Split<'a> {
            Split { rest: Some(self), separator: Utf8Char::new('\0'), separator_str: Some(separator) }
        }

        fn rfind(&self, pattern: &str) -> Option<usize> {
            rfind_bytes(self.as_bytes(), pattern.as_bytes())
        }
    }

    /// The methods with a `char` pattern.
    #[cfg_attr(r2cs, r2cs_inherent)]
    pub trait StrPatternChar {
        fn starts_with(&self, prefix: char) -> bool;
        fn ends_with(&self, suffix: char) -> bool;
        fn split_once(&self, separator: char) -> Option<(&str, &str)>;
        fn split(&self, separator: char) -> Split<'_>;
        fn find(&self, pattern: char) -> Option<usize>;
        fn rfind(&self, pattern: char) -> Option<usize>;
        fn contains(&self, pattern: char) -> bool;
    }

    impl StrPatternChar for str {
        fn starts_with(&self, prefix: char) -> bool {
            StrPatternStr::starts_with(self, from_utf8_unchecked(Utf8Char::new(prefix).as_bytes()))
        }

        fn ends_with(&self, suffix: char) -> bool {
            StrPatternStr::ends_with(self, from_utf8_unchecked(Utf8Char::new(suffix).as_bytes()))
        }

        fn split_once(&self, separator: char) -> Option<(&str, &str)> {
            split_once_bytes(self, Utf8Char::new(separator).as_bytes())
        }

        fn split(&self, separator: char) -> Split<'_> {
            Split { rest: Some(self), separator: Utf8Char::new(separator), separator_str: None }
        }

        fn find(&self, pattern: char) -> Option<usize> {
            find_bytes(self.as_bytes(), Utf8Char::new(pattern).as_bytes(), 0)
        }

        fn rfind(&self, pattern: char) -> Option<usize> {
            rfind_bytes(self.as_bytes(), Utf8Char::new(pattern).as_bytes())
        }

        fn contains(&self, pattern: char) -> bool {
            find_bytes(self.as_bytes(), Utf8Char::new(pattern).as_bytes(), 0).is_some()
        }
    }
}
