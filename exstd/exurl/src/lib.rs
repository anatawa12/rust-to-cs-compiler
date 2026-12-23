//! `url` crate for the C# runtime: `Url` is a `System.Uri` (`r2cs_cs_type`), and the functions
//! that use it are C# expressions (`r2cs_cs`). They do not run in Rust.
//!
//! Only the API used by vrc-get-vpm is implemented. The string form is `AbsoluteUri`, which
//! differs from the url crate in a few points: unreserved characters escaped in the input (`%7E`)
//! are decoded, IDN hosts are kept in Unicode, and `\` is an error instead of `/`.
#![cfg_attr(r2cs, r2cs_name_override = "crt_Url")]

use core::cmp::Ordering;
use excore::hash::{Hash, Hasher};
use serde_core::de::{Deserialize, Deserializer, Error, Visitor};
use serde_core::ser::{Serialize, Serializer};

pub mod parser;

pub use parser::ParseError;

#[cfg_attr(r2cs, r2cs_cs_type = "System.Uri")]
pub struct Url {
    _private: (),
}

impl Url {
    pub fn parse(input: &str) -> Result<Url, ParseError> {
        // `Uri` takes a path without scheme (`/a`, `C:\a`) as a file path; the url crate does not
        if !has_scheme(input) {
            return Err(ParseError::RelativeUrlWithoutBase);
        }
        if !Self::is_absolute_uri(input) {
            return Err(ParseError::Invalid);
        }
        Ok(Self::new_absolute_uri(input))
    }

    #[cfg_attr(r2cs, r2cs_cs = "System.Uri.TryCreate({input}.ToString(), System.UriKind.Absolute, out _)")]
    fn is_absolute_uri(input: &str) -> bool {
        let _ = input;
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "new System.Uri({input}.ToString(), System.UriKind.Absolute)")]
    fn new_absolute_uri(input: &str) -> Url {
        let _ = input;
        unimplemented!()
    }

    /// The serialization of the URL
    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Str({self}.AbsoluteUri)")]
    pub fn as_str(&self) -> &str {
        unimplemented!()
    }

    pub fn scheme(&self) -> &str {
        let s = self.as_str();
        match s.find(':') {
            Some(colon) => &s[..colon],
            None => s,
        }
    }
}

/// scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." ) ":", and not a drive letter
fn has_scheme(input: &str) -> bool {
    let bytes = input.as_bytes();
    let Some(colon) = bytes.iter().position(|&b| b == b':') else {
        return false;
    };
    if colon < 2 || !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    let mut i = 1;
    while i < colon {
        let b = bytes[i];
        if !(b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.') {
            return false;
        }
        i += 1;
    }
    true
}

/// `#[derive(Clone)]` of the url crate: a `Uri` is immutable
impl Clone for Url {
    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    fn clone(&self) -> Self {
        unimplemented!()
    }
}

impl core::str::FromStr for Url {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, ParseError> {
        Self::parse(input)
    }
}

impl<'a> core::convert::TryFrom<&'a str> for Url {
    type Error = ParseError;

    fn try_from(s: &'a str) -> Result<Self, Self::Error> {
        Self::parse(s)
    }
}

/// Display the serialization of this URL.
impl core::fmt::Display for Url {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(self.as_str(), formatter)
    }
}

/// String conversion.
impl core::convert::From<Url> for String {
    fn from(value: Url) -> Self {
        value.as_str().to_string()
    }
}

/// The quoted serialization (the url crate shows the parts of the URL)
impl core::fmt::Debug for Url {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), formatter)
    }
}

/// URLs compare like their serialization.
impl core::cmp::Eq for Url {}

/// URLs compare like their serialization.
impl core::cmp::PartialEq for Url {
    fn eq(&self, other: &Self) -> bool {
        core::cmp::PartialEq::eq(self.as_str(), other.as_str())
    }
}

/// URLs compare like their serialization.
impl core::cmp::Ord for Url {
    fn cmp(&self, other: &Self) -> Ordering {
        core::cmp::Ord::cmp(self.as_str(), other.as_str())
    }
}

/// URLs compare like their serialization.
impl core::cmp::PartialOrd for Url {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(core::cmp::Ord::cmp(self, other))
    }
}

/// URLs hash like their serialization.
impl Hash for Url {
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        Hash::hash(self.as_str(), state)
    }
}

/// Return the serialization of this URL.
impl core::convert::AsRef<str> for Url {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// Serializes this URL into a `serde` stream.
impl Serialize for Url {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

/// Deserializes this URL from a `serde` stream.
impl<'de> Deserialize<'de> for Url {
    fn deserialize<D>(deserializer: D) -> Result<Url, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct UrlVisitor;

        impl Visitor<'_> for UrlVisitor {
            type Value = Url;

            fn expecting(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
                formatter.write_str("a string representing an URL")
            }

            fn visit_str<E>(self, s: &str) -> Result<Self::Value, E>
            where
                E: Error,
            {
                Url::parse(s).map_err(|err| Error::custom(format!("{err}: {s:?}")))
            }
        }

        deserializer.deserialize_str(UrlVisitor)
    }
}
