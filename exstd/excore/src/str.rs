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

    pub trait FromStr: Sized {
        type Err;
        fn from_str(s: &str) -> Result<Self, Self::Err>;
    }

    impl PartialEq for str {
        #[cfg_attr(r2cs, r2cs_cs = "{self} == {_other}")]
        fn eq(&self, _other: &str) -> bool {
            unimplemented!()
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

    /// The order of UTF-16 in C#: only the chars from U+10000 are at another place (before U+E000)
    #[cfg_attr(r2cs, r2cs_cs = "string.CompareOrdinal({_a}, {_b})")]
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

    pub fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
        match run_utf8_validation(v) {
            Ok(()) => Ok(from_utf8_unchecked(v)),
            Err(error) => Err(error),
        }
    }

    // `unsafe` in the real core: the caller has checked the bytes
    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Utf8({_v})")]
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

/// The inherent methods of `str` (`r2cs_inherent`), a C# `string`, one trait for each type of
/// pattern, as the C# overloads (`m_Split(Rune)`, `m_Split(string)`). They do not run in Rust.
///
/// An array of chars as a pattern is a `Rune[]`, converted to `Slice<Rune>`.
pub mod methods {
    use crate::option::Option;

    /// The strings of the chars, for `string.Split`
    #[cfg_attr(r2cs, r2cs_cs = "System.Array.ConvertAll({_chars}.ToArray(), c => c.ToString())")]
    fn strings(_chars: &[char]) -> [&str; 0] {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{_c}.ToString()")]
    fn string(_c: char) -> &'static str {
        unimplemented!()
    }

    /// `string.Split` returns all the parts at once.
    #[cfg_attr(
        r2cs,
        r2cs_cs = "((Slice<string>){_s}.Split({_separators}, System.StringSplitOptions.None)).m_Iter()"
    )]
    fn split_any<'a>(_s: &'a str, _separators: [&str; 0]) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "((Slice<string>){_s}.Split(new[] {{ {_separator} }}, System.StringSplitOptions.None)).m_Iter()"
    )]
    fn split_str<'a>(_s: &'a str, _separator: &str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        unimplemented!()
    }

    /// The parts of `s` before `at` and from `at + len`, or `None` for a negative `at`.
    #[cfg_attr(
        r2cs,
        r2cs_cs = "{_at} < 0 ? crt_Core.mod_Option.s_Option<(string, string)>.v_None.instance : crt_Core.mod_Option.s_Option<(string, string)>.v_Some.ctor(({_s}.Substring(0, {_at}), {_s}.Substring({_at} + {_len})))"
    )]
    fn split_once_at(_s: &str, _at: i32, _len: i32) -> Option<(&str, &str)> {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{_s}.IndexOf({_pattern}, System.StringComparison.Ordinal)")]
    fn index_of(_s: &str, _pattern: &str) -> i32 {
        unimplemented!()
    }

    /// The first of any of the chars.
    fn index_of_any(s: &str, patterns: &[char]) -> i32 {
        let mut first = -1;
        for &c in patterns {
            let index = index_of(s, string(c));
            if index >= 0 && (first < 0 || index < first) {
                first = index;
            }
        }
        first
    }

    #[cfg_attr(r2cs, r2cs_cs = "{_s}.Length")]
    fn length(_s: &str) -> i32 {
        unimplemented!()
    }

    /// The length of the char at the index.
    #[cfg_attr(r2cs, r2cs_cs = "char.IsHighSurrogate({_s}, {_index}) ? 2 : 1")]
    fn char_length(_s: &str, _index: i32) -> i32 {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "crt_Core.mod_Option.s_Option<string>.v_Some.ctor({_s}.Substring({_start}))")]
    fn some_from(_s: &str, _start: i32) -> Option<&str> {
        unimplemented!()
    }

    /// The methods without a pattern.
    #[cfg_attr(r2cs, r2cs_inherent)]
    pub trait Str {
        fn is_empty(&self) -> bool;
        fn as_bytes(&self) -> &[u8];
        fn trim(&self) -> &str;
        fn trim_start(&self) -> &str;
        fn lines<'a>(&'a self) -> Box<dyn Iterator<Item = &'a str> + 'a>;
    }

    impl Str for str {
        #[cfg_attr(r2cs, r2cs_cs = "{self}.Length == 0")]
        fn is_empty(&self) -> bool {
            unimplemented!()
        }

        #[cfg_attr(r2cs, r2cs_cs = "System.Text.Encoding.UTF8.GetBytes({self})")]
        fn as_bytes(&self) -> &[u8] {
            unimplemented!()
        }

        // the same whitespaces as Rust's
        #[cfg_attr(r2cs, r2cs_cs = "{self}.Trim()")]
        fn trim(&self) -> &str {
            unimplemented!()
        }

        #[cfg_attr(r2cs, r2cs_cs = "{self}.TrimStart()")]
        fn trim_start(&self) -> &str {
            unimplemented!()
        }

        // split at `\n` or `\r\n`, without a last empty line. A last `\r` without `\n` stays.
        #[cfg_attr(
            r2cs,
            r2cs_cs = "{{ var lines = {self}.Replace(\"\\r\\n\", \"\\n\").Split('\\n'); if (lines[lines.Length - 1].Length == 0) System.Array.Resize(ref lines, lines.Length - 1); return ((Slice<string>)lines).m_Iter(); }}"
        )]
        fn lines<'a>(&'a self) -> Box<dyn Iterator<Item = &'a str> + 'a> {
            unimplemented!()
        }
    }

    /// The methods with a `&str` pattern.
    #[cfg_attr(r2cs, r2cs_inherent)]
    pub trait StrPatternStr {
        fn strip_prefix<'a>(&'a self, prefix: &str) -> Option<&'a str>;
        fn starts_with(&self, prefix: &str) -> bool;
        fn ends_with(&self, suffix: &str) -> bool;
        fn split_once<'a>(&'a self, separator: &str) -> Option<(&'a str, &'a str)>;
        fn split<'a>(&'a self, separator: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a>;
        fn contains(&self, pattern: &str) -> bool;
    }

    impl StrPatternStr for str {
        fn strip_prefix<'a>(&'a self, prefix: &str) -> Option<&'a str> {
            if StrPatternStr::starts_with(self, prefix) {
                some_from(self, length(prefix))
            } else {
                Option::None
            }
        }

        #[cfg_attr(r2cs, r2cs_cs = "{self}.StartsWith({_prefix}, System.StringComparison.Ordinal)")]
        fn starts_with(&self, _prefix: &str) -> bool {
            unimplemented!()
        }

        #[cfg_attr(r2cs, r2cs_cs = "{self}.EndsWith({_suffix}, System.StringComparison.Ordinal)")]
        fn ends_with(&self, _suffix: &str) -> bool {
            unimplemented!()
        }

        fn split_once<'a>(&'a self, separator: &str) -> Option<(&'a str, &'a str)> {
            split_once_at(self, index_of(self, separator), length(separator))
        }

        fn split<'a>(&'a self, separator: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
            split_str(self, separator)
        }

        fn contains(&self, pattern: &str) -> bool {
            index_of(self, pattern) >= 0
        }
    }

    /// The methods with a `char` pattern.
    #[cfg_attr(r2cs, r2cs_inherent)]
    pub trait StrPatternChar {
        fn starts_with(&self, prefix: char) -> bool;
        fn ends_with(&self, suffix: char) -> bool;
        fn split_once(&self, separator: char) -> Option<(&str, &str)>;
        fn split<'a>(&'a self, separator: char) -> Box<dyn Iterator<Item = &'a str> + 'a>;
        fn contains(&self, pattern: char) -> bool;
    }

    impl StrPatternChar for str {
        fn starts_with(&self, prefix: char) -> bool {
            StrPatternStr::starts_with(self, string(prefix))
        }

        fn ends_with(&self, suffix: char) -> bool {
            StrPatternStr::ends_with(self, string(suffix))
        }

        fn split_once(&self, separator: char) -> Option<(&str, &str)> {
            StrPatternStr::split_once(self, string(separator))
        }

        fn split<'a>(&'a self, separator: char) -> Box<dyn Iterator<Item = &'a str> + 'a> {
            StrPatternStr::split(self, string(separator))
        }

        fn contains(&self, pattern: char) -> bool {
            StrPatternStr::contains(self, string(pattern))
        }
    }

    /// The methods with an array of chars as the pattern: any of them.
    #[cfg_attr(r2cs, r2cs_inherent)]
    pub trait StrPatternChars {
        fn strip_prefix(&self, prefixes: &[char]) -> Option<&str>;
        fn split_once(&self, separators: &[char]) -> Option<(&str, &str)>;
        fn split<'a>(&'a self, separators: &[char]) -> Box<dyn Iterator<Item = &'a str> + 'a>;
        fn contains(&self, patterns: &[char]) -> bool;
    }

    impl StrPatternChars for str {
        fn strip_prefix(&self, prefixes: &[char]) -> Option<&str> {
            if index_of_any(self, prefixes) == 0 {
                some_from(self, char_length(self, 0))
            } else {
                Option::None
            }
        }

        fn split_once(&self, separators: &[char]) -> Option<(&str, &str)> {
            let index = index_of_any(self, separators);
            split_once_at(self, index, if index < 0 { 0 } else { char_length(self, index) })
        }

        fn split<'a>(&'a self, separators: &[char]) -> Box<dyn Iterator<Item = &'a str> + 'a> {
            split_any(self, strings(separators))
        }

        fn contains(&self, patterns: &[char]) -> bool {
            index_of_any(self, patterns) >= 0
        }
    }
}
