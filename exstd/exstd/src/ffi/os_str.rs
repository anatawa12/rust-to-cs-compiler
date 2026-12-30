use exalloc::borrow::ToOwned;
use excore::convert::AsRef;
use std::ops::Deref;

/// The C# `string`, as `str`. The functions with `r2cs_cs` do not run in Rust.
#[cfg_attr(r2cs, r2cs_cs_type = "string")]
pub struct OsStr(());

#[cfg_attr(r2cs, r2cs_cs = "{_s}")]
fn os_str_of(_s: &str) -> &OsStr {
    unimplemented!()
}

#[cfg_attr(r2cs, r2cs_cs = "{_s}")]
fn os_string_of(_s: String) -> OsString {
    unimplemented!()
}

impl OsStr {
    pub fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &OsStr {
        s.as_ref()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub(crate) fn text(&self) -> &str {
        unimplemented!()
    }

    /// UTF-8
    pub fn as_encoded_bytes(&self) -> &[u8] {
        self.text().as_bytes()
    }

    pub fn is_empty(&self) -> bool {
        self.text().is_empty()
    }

    pub fn to_os_string(&self) -> OsString {
        os_string_of(self.text().to_string())
    }

    pub fn as_os_str(&self) -> &Self {
        self
    }

    pub fn to_str(&self) -> Option<&str> {
        Some(self.text())
    }

    pub fn to_string_lossy(&self) -> &str {
        self.text()
    }
}

impl PartialEq for OsStr {
    fn eq(&self, other: &Self) -> bool {
        self.text() == other.text()
    }
}

impl Eq for OsStr {}

impl PartialEq for OsString {
    fn eq(&self, other: &Self) -> bool {
        self.text() == other.text()
    }
}

impl Eq for OsString {}

impl excore::hash::Hash for OsStr {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        excore::hash::Hash::hash(self.text(), state)
    }
}

impl excore::hash::Hash for OsString {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        excore::hash::Hash::hash(self.text(), state)
    }
}

impl excore::borrow::Borrow<OsStr> for OsString {
    fn borrow(&self) -> &OsStr {
        self
    }
}

#[cfg_attr(r2cs, r2cs_cs_type = "string")]
pub struct OsString(());

impl OsString {
    pub fn new() -> Self {
        os_string_of(String::new())
    }

    pub fn with_capacity(_capacity: usize) -> Self {
        OsString::new()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub(crate) fn text(&self) -> &str {
        unimplemented!()
    }

    pub fn push<T: AsRef<OsStr>>(&mut self, s: T) {
        self.append(s.as_ref().text());
    }

    // `&mut self` is a `ref string` in C#
    #[cfg_attr(r2cs, r2cs_cs = "{self} += {_s}")]
    fn append(&mut self, _s: &str) {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub fn into_string(self) -> Result<String, OsString> {
        unimplemented!()
    }
}

impl Default for OsString {
    fn default() -> Self {
        OsString::new()
    }
}

impl<T: ?Sized + AsRef<OsStr>> From<&T> for OsString {
    fn from(value: &T) -> Self {
        value.as_ref().to_os_string()
    }
}

impl ToOwned for OsStr {
    type Owned = OsString;

    fn to_owned(&self) -> OsString {
        self.to_os_string()
    }
}

impl AsRef<OsStr> for OsStr {
    fn as_ref(&self) -> &OsStr {
        self
    }
}

impl AsRef<OsStr> for str {
    fn as_ref(&self) -> &OsStr {
        os_str_of(self)
    }
}

impl AsRef<OsStr> for String {
    fn as_ref(&self) -> &OsStr {
        os_str_of(self)
    }
}

impl From<String> for OsString {
    fn from(value: String) -> Self {
        os_string_of(value)
    }
}

impl Deref for OsString {
    type Target = OsStr;

    fn deref(&self) -> &Self::Target {
        os_str_of(self.text())
    }
}

impl Clone for OsString {
    fn clone(&self) -> Self {
        self.to_os_string()
    }
}

impl AsRef<OsStr> for OsString {
    fn as_ref(&self) -> &OsStr {
        self.deref()
    }
}

impl excore::fmt::Debug for OsStr {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        excore::fmt::Debug::fmt(self.text(), f)
    }
}

impl excore::fmt::Debug for OsString {
    fn fmt(&self, f: &mut excore::fmt::Formatter<'_>) -> excore::fmt::Result {
        excore::fmt::Debug::fmt(self.text(), f)
    }
}
