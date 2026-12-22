use std::cmp::Ordering;

pub struct String(Vec<u8>);

/// native
impl String {
    #[cfg_attr(r2cs, r2cs_native)]
    pub fn as_str(&self) -> &str {
        panic!()
    }

    #[cfg_attr(r2cs, r2cs_native)]
    pub fn push(&mut self, _ch: char) {
        panic!()
    }

    #[cfg_attr(r2cs, r2cs_native)]
    pub fn into_boxed_str(self) -> Box<str> {
        panic!()
    }
}

impl String {
    pub fn new() -> String {
        String(Vec::new())
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn push_str(&mut self, s: &str) {
        self.0.extend_from_slice(s.as_bytes());
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    pub fn from_utf8(vec: Vec<u8>) -> Result<String, FromUtf8Error> {
        match excore::str::converts::from_utf8(&vec) {
            excore::result::Result::Ok(_) => Ok(String(vec)),
            excore::result::Result::Err(error) => Err(FromUtf8Error { bytes: vec, error }),
        }
    }

    // the invalid sequences are replaced by U+FFFD by the decoder of C#, which (like Rust) replaces
    // each maximal invalid subpart
    #[cfg_attr(r2cs, r2cs_native)]
    pub fn from_utf8_lossy(_v: &[u8]) -> std::borrow::Cow<'_, str> {
        panic!()
    }

    pub fn truncate(&mut self, new_len: usize) {
        if new_len <= self.len() {
            assert!(self.as_str().is_char_boundary(new_len), "new_len is not a char boundary");
            self.0.truncate(new_len);
        }
    }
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
    fn clone(&self) -> Self {
        let mut s = String::new();
        s.push_str(self.as_str());
        s
    }
}

#[allow(clippy::derivable_impls)]
impl Default for String {
    fn default() -> Self {
        String(Vec::new())
    }
}

impl From<&str> for String {
    fn from(s: &str) -> String {
        let mut result = String::new();
        result.push_str(s);
        result
    }
}

impl From<&String> for String {
    fn from(s: &String) -> String {
        s.clone()
    }
}

impl From<Box<str>> for String {
    fn from(s: Box<str>) -> String {
        String::from(&*s)
    }
}

impl From<String> for Box<str> {
    fn from(s: String) -> Box<str> {
        s.into_boxed_str()
    }
}

impl From<char> for String {
    fn from(c: char) -> String {
        let mut result = String::new();
        result.push(c);
        result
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

impl excore::fmt::Write for String {
    fn write_str(&mut self, s: &str) -> excore::fmt::Result {
        self.push_str(s);
        Ok(())
    }
}

impl excore::hash::Hash for String {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        // same as Hash for str
        state.write_str(self.as_str())
    }
}

impl FromIterator<char> for String {
    fn from_iter<I: IntoIterator<Item = char>>(iter: I) -> String {
        let mut result = String::new();
        result.extend(iter);
        result
    }
}

impl<'a> FromIterator<&'a str> for String {
    fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> String {
        let mut result = String::new();
        result.extend(iter);
        result
    }
}

impl FromIterator<String> for String {
    fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> String {
        let mut result = String::new();
        result.extend(iter);
        result
    }
}

impl Extend<char> for String {
    fn extend<I: IntoIterator<Item = char>>(&mut self, iter: I) {
        for ch in iter {
            self.push(ch);
        }
    }
}

impl<'a> Extend<&'a str> for String {
    fn extend<I: IntoIterator<Item = &'a str>>(&mut self, iter: I) {
        for s in iter {
            self.push_str(s);
        }
    }
}

impl Extend<String> for String {
    fn extend<I: IntoIterator<Item = String>>(&mut self, iter: I) {
        for s in iter {
            self.push_str(s.as_str());
        }
    }
}

pub trait ToString {
    fn to_string(&self) -> String;
}

// the real alloc also has impls for `str`, `String`, `char`, ... by specialization, which do the
// same as this one
impl<T: excore::fmt::Display + ?Sized> ToString for T {
    fn to_string(&self) -> String {
        let mut buf = String::new();
        let mut f = excore::fmt::Formatter::new(&mut buf);
        if excore::fmt::Display::fmt(self, &mut f).is_err() {
            panic!("a Display implementation returned an error unexpectedly");
        }
        buf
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
