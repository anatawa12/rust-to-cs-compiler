//! `uuid` crate for the C# runtime. Only the API used by vrc-get-vpm is implemented: the random
//! bytes of `new_v4` are from `System.Guid` (`r2cs_cs`), which does not run in Rust.
#![cfg_attr(r2cs, r2cs_name_override = "crt_Uuid")]

mod fmt;
mod v4;

/// A 128-bit (16 byte) buffer containing the UUID.
pub type Bytes = [u8; 16];

/// A Universally Unique Identifier (UUID).
#[derive(Clone, Copy)]
pub struct Uuid(Bytes);

impl Uuid {
    /// Creates a UUID using the supplied bytes.
    pub const fn from_bytes(bytes: Bytes) -> Uuid {
        Uuid(bytes)
    }

    /// Returns the bytes of the UUID.
    pub const fn as_bytes(&self) -> &Bytes {
        &self.0
    }
}
