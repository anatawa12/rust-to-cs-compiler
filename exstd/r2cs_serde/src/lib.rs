//! What the transpiler uses in place of parts of the code that serde_derive generates.
//!
//! The identifiers of the fields of a struct and of the variants of an enum (`enum __Field`) are
//! `u32`s in C#, the index of the variant of `__Field`, and their `Deserialize` impl calls
//! [`deserialize_identifier`] with the names (see `serde_identifier` of the transpiler), in place of
//! a `__FieldVisitor` for each type.
//!
//! In the `visit_map` of the visitor of a struct, the arm of each field, which checks for a
//! duplicate and reads the value, is a call of [`next_field`] (see `serde_visit_map` of the
//! transpiler).
#![cfg_attr(r2cs, r2cs_name_override = "crt_R2csSerde")]

use core::fmt;
use serde_core::de::{Deserialize, Deserializer, Error, MapAccess, Unexpected, Visitor};

/// Reads the value of the field `name` of a struct into `slot`, or fails if it was read already,
/// as an arm of the `visit_map` of serde_derive does:
///
/// ```ignore
/// __Field::__field0 => {
///     if Option::is_some(&__field0) {
///         return Err(<__A::Error as Error>::duplicate_field("name"));
///     }
///     __field0 = Some(MapAccess::next_value::<T>(&mut __map)?);
/// }
/// ```
pub fn next_field<'de, A: MapAccess<'de>, T: Deserialize<'de>>(
    map: &mut A,
    slot: &mut Option<T>,
    name: &'static str,
) -> Result<(), A::Error> {
    if slot.is_some() {
        return Err(A::Error::duplicate_field(name));
    }
    *slot = Some(map.next_value::<T>()?);
    Ok(())
}

/// `fallthrough` of [`deserialize_identifier`] with no identifier for the unknown names.
pub const NO_FALLTHROUGH: u32 = u32::MAX;

/// Deserializes an identifier as serde_derive's `__FieldVisitor` does: `names[i]` is a name of the
/// identifier `indexes[i]` (a name or an alias), and `count` identifiers are known. An unknown name
/// or index is `fallthrough` (`__ignore` of a struct, a variant with `#[serde(other)]`), or, with
/// [`NO_FALLTHROUGH`], an error: `unknown_variant` or `unknown_field` with `names`.
pub fn deserialize_identifier<'de, D: Deserializer<'de>>(
    deserializer: D,
    names: &'static [&'static str],
    indexes: &'static [u32],
    count: u32,
    fallthrough: u32,
    is_variant: bool,
) -> Result<u32, D::Error> {
    deserializer.deserialize_identifier(IdentifierVisitor { names, indexes, count, fallthrough, is_variant })
}

struct IdentifierVisitor {
    names: &'static [&'static str],
    indexes: &'static [u32],
    count: u32,
    fallthrough: u32,
    is_variant: bool,
}

impl IdentifierVisitor {
    fn find(&self, name: &[u8]) -> Option<u32> {
        let mut i = 0;
        while i < self.names.len() {
            if self.names[i].as_bytes() == name {
                return Some(self.indexes[i]);
            }
            i += 1;
        }
        None
    }

    fn unknown<E: Error>(&self, value: &str) -> Result<u32, E> {
        if self.fallthrough != NO_FALLTHROUGH {
            Ok(self.fallthrough)
        } else if self.is_variant {
            Err(E::unknown_variant(value, self.names))
        } else {
            Err(E::unknown_field(value, self.names))
        }
    }
}

impl<'de> Visitor<'de> for IdentifierVisitor {
    type Value = u32;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(if self.is_variant { "variant identifier" } else { "field identifier" })
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<u32, E> {
        if value < self.count as u64 {
            Ok(value as u32)
        } else if self.fallthrough != NO_FALLTHROUGH {
            Ok(self.fallthrough)
        } else {
            let kind = if self.is_variant { "variant" } else { "field" };
            let expected = format!("{kind} index 0 <= i < {}", self.count);
            Err(E::invalid_value(Unexpected::Unsigned(value), &expected.as_str()))
        }
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<u32, E> {
        match self.find(value.as_bytes()) {
            Some(index) => Ok(index),
            None => self.unknown(value),
        }
    }

    fn visit_bytes<E: Error>(self, value: &[u8]) -> Result<u32, E> {
        match self.find(value) {
            Some(index) => Ok(index),
            None if self.fallthrough != NO_FALLTHROUGH => Ok(self.fallthrough),
            None => self.unknown(&String::from_utf8_lossy(value)),
        }
    }
}
