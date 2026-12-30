//! `indexmap` crate for the C# runtime.
//!
//! Only the API used by vrc-get-vpm is implemented, with the bounds of indexmap. The hash table
//! (key -> index) is a `Dictionary` of C# (`dotnet/r2CsRuntime/Indexmap/`); the keys are hashed and
//! compared with the witnesses of the bounds.
#![cfg_attr(r2cs, r2cs_name_override = "crt_Indexmap")]

mod inner;
pub mod map;
mod serde;

pub use map::IndexMap;
