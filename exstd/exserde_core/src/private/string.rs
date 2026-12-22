// `serde_core/src/private/string.rs` of serde (with `std`).
use std::borrow::Cow;

#[doc(hidden)]
pub fn from_utf8_lossy(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}
