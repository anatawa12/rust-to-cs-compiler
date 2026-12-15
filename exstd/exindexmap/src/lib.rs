//! `indexmap` crate for the C# runtime.
//!
//! Only the API used by vrc-get-vpm is implemented. The hash table is native
//! (`dotnet/r2CsRuntime/Indexmap/`), and so are hashing and comparing keys: they need
//! runtime dispatch because keys are often builtin types like `RustStr`, which cannot
//! implement trait interfaces.
#![cfg_attr(r2cs, r2cs_name_override = "crt_Indexmap")]

pub mod map;

pub use map::IndexMap;
