use std::borrow::Cow;
use exalloc::borrow::ToOwned;
use excore::convert::AsRef;
use std::ops::Deref;

pub struct OsStr([u8]);

/// Native functions
impl OsStr {
    #[cfg_attr(r2cs, r2cs_native)]
    #[allow(clippy::unconditional_recursion)]
    pub fn from_encoded_bytes_unchecked<'a>(bytes: &'a [u8]) -> &'a OsStr {
        OsStr::from_encoded_bytes_unchecked(bytes)
    }
}

impl OsStr {
    pub fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &OsStr {
        s.as_ref()
    }

    pub fn as_encoded_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn to_os_string(&self) -> OsString {
        OsString(self.0.to_vec())
    }

    pub fn as_os_str(&self) -> &Self {
        self
    }

    pub fn starts_with(&self, prefix: &OsStr) -> bool {
        self.0.starts_with(&prefix.0)
    }

    pub fn ends_with(&self, suffix: &OsStr) -> bool {
        self.0.ends_with(&suffix.0)
    }

    pub fn to_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }

    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Str(System.Text.Encoding.UTF8.GetString({self}.f_0.ToArray()))")]
    pub fn to_string_lossy(&self) -> Box<str> {
        String::from_utf8_lossy(&self.0).into()
    }
}

impl PartialEq for OsStr {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for OsStr {}

impl PartialEq for OsString {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for OsString {}

impl excore::hash::Hash for OsStr {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        state.write_length_prefix(self.0.len());
        state.write(&self.0)
    }
}

impl excore::hash::Hash for OsString {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        let os_str: &OsStr = self;
        excore::hash::Hash::hash(os_str, state)
    }
}

impl excore::borrow::Borrow<OsStr> for OsString {
    fn borrow(&self) -> &OsStr {
        self
    }
}

pub struct OsString(Vec<u8>);

/// Native functions
impl OsString {}

impl OsString {
    pub fn new() -> Self {
        OsString(Vec::new())
    }

    pub fn with_capacity(capacity: usize) -> Self {
        OsString(Vec::with_capacity(capacity))
    }

    pub fn push<T: AsRef<OsStr>>(&mut self, s: T) {
        self.0.extend_from_slice(&s.as_ref().0);
    }

    pub(crate) fn truncate(&mut self, position: usize) {
        if position != self.len() && (self.0[position] as i8) < -64 {
            panic!("attempt to truncate to a non-utf8 position");
        }
        self.0.truncate(position);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn reserve(&mut self, p0: usize) {
        self.0.reserve(p0);
    }

    pub fn into_string(self) -> Result<String, OsString> {
        String::from_utf8(self.0).map_err(|e| OsString(e.into_bytes()))
    }
}

impl<T: ?Sized + AsRef<OsStr>> From<&T> for OsString {
    fn from(value: &T) -> Self {
        OsString(value.as_ref().0.to_vec())
    }
}

impl ToOwned for OsStr {
    type Owned = OsString;

    fn to_owned(&self) -> OsString {
        OsString(self.0.to_vec())
    }
}

impl AsRef<OsStr> for OsStr {
    fn as_ref(&self) -> &OsStr {
        self
    }
}

impl AsRef<OsStr> for str {
    fn as_ref(&self) -> &OsStr {
        OsStr::from_encoded_bytes_unchecked(self.as_bytes())
    }
}

impl AsRef<OsStr> for String {
    fn as_ref(&self) -> &OsStr {
        AsRef::<OsStr>::as_ref(self.as_str())
    }
}

impl From<String> for OsString {
    fn from(value: String) -> Self {
        Self(value.into_bytes())
    }
}

impl Deref for OsString {
    type Target = OsStr;

    fn deref(&self) -> &Self::Target {
        OsStr::from_encoded_bytes_unchecked(self.0.as_slice())
    }
}

impl Clone for OsString {
    fn clone(&self) -> Self {
        OsString(self.0.clone())
    }
}

impl AsRef<OsStr> for OsString {
    fn as_ref(&self) -> &OsStr {
        self.deref()
    }
}

// the string lossily, quoted and escaped as a `str` (the real one escapes the invalid bytes)
impl excore::fmt::Debug for OsStr {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        let lossy = self.to_string_lossy();
        excore::fmt::Debug::fmt(&*lossy, f)
    }
}

impl excore::fmt::Debug for OsString {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        excore::fmt::Debug::fmt(&**self, f)
    }
}
