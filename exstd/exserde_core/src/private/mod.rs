//! `serde_core/src/private` of serde (`__private` of serde_core): what the real serde (the facade
//! with the derives' helpers, transpiled as it is) uses. `InPlaceSeed` is omitted, as
//! `deserialize_in_place` is.
mod content;

#[doc(hidden)]
pub mod size_hint;

#[doc(hidden)]
pub mod string;

#[doc(hidden)]
pub use self::content::Content;
