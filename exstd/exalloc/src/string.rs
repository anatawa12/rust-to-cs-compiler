use std::cmp::Ordering;

/// The C# `string`. The functions are C# expressions (`r2cs_cs`) and do not run in Rust. The
/// methods that change the string are assignments, written by the transpiler
/// (`src/codegen/body/emitter/strings.rs`), and those that `str` has are the same methods.
#[cfg_attr(r2cs, r2cs_cs_type = "string")]
pub struct String(());

impl String {
    #[cfg_attr(r2cs, r2cs_cs = "\"\"")]
    pub fn new() -> String {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "\"\"")]
    pub fn with_capacity(_capacity: usize) -> String {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub fn as_str(&self) -> &str {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub fn into_boxed_str(self) -> Box<str> {
        unimplemented!()
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }

    pub fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.as_str().as_bytes().to_vec()
    }

    pub fn from_utf8(vec: Vec<u8>) -> Result<String, FromUtf8Error> {
        match excore::str::converts::from_utf8(&vec) {
            Ok(s) => Ok(from(s)),
            Err(error) => Err(FromUtf8Error { bytes: vec, error }),
        }
    }

    // the caller has checked the bytes
    pub fn from_utf8_unchecked(bytes: Vec<u8>) -> String {
        from(excore::str::converts::from_utf8_unchecked(&bytes))
    }

    // the invalid sequences are replaced by U+FFFD by the decoder of C#, which (like Rust) replaces
    // each maximal invalid subpart
    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Utf8({_v})")]
    pub fn from_utf8_lossy(_v: &[u8]) -> std::borrow::Cow<'_, str> {
        unimplemented!()
    }
}

/// The same string in C#
#[cfg_attr(r2cs, r2cs_cs = "{_s}")]
fn from(_s: &str) -> String {
    unimplemented!()
}

/// The error of `String::from_utf8`.
pub struct FromUtf8Error {
    bytes: Vec<u8>,
    // excore's (the same C# type as the real one), for its `Debug` and `Display` in excore
    error: excore::str::error::Utf8Error,
}

impl FromUtf8Error {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn utf8_error(&self) -> excore::str::error::Utf8Error {
        self.error.clone()
    }
}

impl excore::fmt::Debug for FromUtf8Error {
    // `derive(Debug)` in the real one
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        f.write_str("FromUtf8Error { bytes: ")?;
        excore::fmt::Debug::fmt(self.bytes.as_slice(), f)?;
        f.write_str(", error: ")?;
        excore::fmt::Debug::fmt(&self.error, f)?;
        f.write_str(" }")
    }
}

impl excore::fmt::Display for FromUtf8Error {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        excore::fmt::Display::fmt(&self.error, f)
    }
}

impl Clone for String {
    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    fn clone(&self) -> Self {
        unimplemented!()
    }
}

impl Default for String {
    fn default() -> Self {
        String::new()
    }
}

impl From<&str> for String {
    fn from(s: &str) -> String {
        from(s)
    }
}

impl From<&String> for String {
    fn from(s: &String) -> String {
        s.clone()
    }
}

impl From<Box<str>> for String {
    fn from(s: Box<str>) -> String {
        from(&s)
    }
}

impl From<String> for Box<str> {
    fn from(s: String) -> Box<str> {
        s.into_boxed_str()
    }
}

impl From<char> for String {
    #[cfg_attr(r2cs, r2cs_cs = "{_c}.ToString()")]
    fn from(_c: char) -> String {
        unimplemented!()
    }
}

impl PartialEq for String {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for String {}

impl PartialOrd for String {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for String {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

// `impl_eq!` of alloc
impl PartialEq<str> for String {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<String> for str {
    fn eq(&self, other: &String) -> bool {
        self == other.as_str()
    }
}

impl<'a> PartialEq<&'a str> for String {
    fn eq(&self, other: &&'a str) -> bool {
        self.as_str() == *other
    }
}

impl<'a> PartialEq<String> for &'a str {
    fn eq(&self, other: &String) -> bool {
        *self == other.as_str()
    }
}

impl excore::hash::Hash for String {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        // same as Hash for str
        excore::hash::Hash::hash(self.as_str(), state)
    }
}

impl FromIterator<char> for String {
    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Concat({_iter})")]
    fn from_iter<I: IntoIterator<Item = char>>(_iter: I) -> String {
        unimplemented!()
    }
}

impl<'a> FromIterator<&'a str> for String {
    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Concat({_iter})")]
    fn from_iter<I: IntoIterator<Item = &'a str>>(_iter: I) -> String {
        unimplemented!()
    }
}

impl FromIterator<String> for String {
    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Concat({_iter})")]
    fn from_iter<I: IntoIterator<Item = String>>(_iter: I) -> String {
        unimplemented!()
    }
}

pub trait ToString {
    fn to_string(&self) -> String;
}

// the real alloc also has impls for `str`, `String`, `char`, ... by specialization, which do the
// same as this one
impl<T: excore::fmt::Display + ?Sized> ToString for T {
    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.FmtHelper.Display<P_T, W_T_Display>({self})")]
    fn to_string(&self) -> String {
        unimplemented!()
    }
}

impl excore::fmt::Display for String {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        excore::fmt::Display::fmt(self.as_str(), f)
    }
}

impl excore::fmt::Debug for String {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        excore::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl excore::convert::AsRef<str> for String {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl excore::convert::AsRef<[u8]> for String {
    fn as_ref(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}
