//! serde_json (with `preserve_order`), written from its source for the C# runtime.
//!
//! The names and the generic parameters of the public items follow serde_json, so the C# names
//! match what the crates using the real serde_json see. Omitted: `from_reader` (no `io::Read`),
//! `StreamDeserializer`, `RawValue` and `arbitrary_precision`.
#![cfg_attr(r2cs, r2cs_name_override = "crt_SerdeJson")]

extern crate serde_core as serde;

pub use crate::de::{from_slice, from_str, Deserializer};
pub use crate::error::{Error, Result};
pub use crate::ser::{to_string, to_string_pretty, to_vec, to_vec_pretty};
pub use crate::ser::{to_writer, to_writer_pretty, Serializer};
pub use crate::value::{from_value, to_value, Map, Number, Value};

pub mod de;
pub mod error;
pub mod map;
pub mod ser;
pub mod value;

mod io {
    pub use std::io::{Error, ErrorKind, Result, Write};
}
mod number;
mod read;
