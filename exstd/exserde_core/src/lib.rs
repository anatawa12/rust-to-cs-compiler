//! `serde` (`serde_core`, where serde defines its traits) for the C# runtime.
//!
//! The traits have every method of serde, as the crates transpiled implement them in full
//! (vrc-get-vpm forwards every method of `Deserializer` and `Visitor`). The impls are only for the
//! types those crates use.
#![cfg_attr(r2cs, r2cs_name_override = "crt_SerdeCore")]

#[macro_use]
mod macros;

pub mod de;
#[doc(hidden)]
pub mod private;
pub mod ser;

pub use de::{Deserialize, Deserializer};
pub use ser::{Serialize, Serializer};
