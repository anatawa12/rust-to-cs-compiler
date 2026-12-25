//! What the transpiler uses in place of parts of the code that serde_derive generates.
//!
//! The identifiers of the fields of a struct and of the variants of an enum (`enum __Field`) are
//! `u32`s in C#, the index of the variant of `__Field`, and their `Deserialize` impl calls
//! [`deserialize_identifier`] with the names (see `serde_identifier` of the transpiler), in place of
//! a `__FieldVisitor` for each type.
//!
//! The identifier of a struct with `#[serde(flatten)]` fields has a variant for the other keys
//! (`__other(Content)`, kept for the flattened fields): it is a [`FlatIdentifier`], read by
//! [`deserialize_flat_identifier`].
//!
//! In the `visit_map` of the visitor of a struct, the arm of each field, which checks for a
//! duplicate and reads the value, is a call of [`next_field`] (see `serde_visit_map` of the
//! transpiler).
#![cfg_attr(r2cs, r2cs_name_override = "crt_R2csSerde")]

use core::fmt;
use serde_core::de::value::{BorrowedBytesDeserializer, BorrowedStrDeserializer, BytesDeserializer};
use serde_core::de::{
    Deserialize, DeserializeSeed, Deserializer, Error, IntoDeserializer, MapAccess, Unexpected, Visitor,
};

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

/// The identifier of a key of a struct with `#[serde(flatten)]` fields (serde_derive's `__Field`
/// with `__other(Content)`): a field, the index of its variant, or another key, as `O` (serde's
/// `Content`, private to serde_derive's expansions).
pub enum FlatIdentifier<O> {
    Field(u32),
    Other(O),
}

/// Deserializes the identifier of a key of a struct with `#[serde(flatten)]` fields as
/// serde_derive's `__FieldVisitor` does: `names[i]` is a name of the field `indexes[i]`. Any other
/// key is deserialized with `seed` (serde's `ContentVisitor`) from the value that the visitor is
/// given, which makes the same `Content` as the visitor (`Content::String` from `visit_str`,
/// `Content::Str` from `visit_borrowed_str`, `Content::U8` from `visit_u8`, ..).
// (with `--serde-json`, the deserializers of serde_core's `value` that it reads the other keys with
// are left out: `deserialize_json_flat_identifier` is called)
#[cfg_attr(r2cs_serde_json, r2cs_skip)]
pub fn deserialize_flat_identifier<'de, D: Deserializer<'de>, S: DeserializeSeed<'de>>(
    deserializer: D,
    names: &'static [&'static str],
    indexes: &'static [u32],
    seed: S,
) -> Result<FlatIdentifier<S::Value>, D::Error> {
    deserializer.deserialize_identifier(FlatIdentifierVisitor { names, indexes, seed })
}

struct FlatIdentifierVisitor<S> {
    names: &'static [&'static str],
    indexes: &'static [u32],
    seed: S,
}

impl<'de, S: DeserializeSeed<'de>> FlatIdentifierVisitor<S> {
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

    #[cfg_attr(r2cs_serde_json, r2cs_skip)]
    fn other<D: Deserializer<'de>>(self, deserializer: D) -> Result<FlatIdentifier<S::Value>, D::Error> {
        Ok(FlatIdentifier::Other(self.seed.deserialize(deserializer)?))
    }
}

#[cfg_attr(r2cs_serde_json, r2cs_skip)]
impl<'de, S: DeserializeSeed<'de>> Visitor<'de> for FlatIdentifierVisitor<S> {
    type Value = FlatIdentifier<S::Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("field identifier")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_i8<E: Error>(self, value: i8) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_i16<E: Error>(self, value: i16) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_i32<E: Error>(self, value: i32) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_u8<E: Error>(self, value: u8) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_u16<E: Error>(self, value: u16) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_u32<E: Error>(self, value: u32) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_f32<E: Error>(self, value: f32) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_char<E: Error>(self, value: char) -> Result<Self::Value, E> {
        self.other(value.into_deserializer())
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        self.other(().into_deserializer())
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        match self.find(value.as_bytes()) {
            Some(index) => Ok(FlatIdentifier::Field(index)),
            None => self.other(value.to_string().into_deserializer()),
        }
    }

    fn visit_borrowed_str<E: Error>(self, value: &'de str) -> Result<Self::Value, E> {
        match self.find(value.as_bytes()) {
            Some(index) => Ok(FlatIdentifier::Field(index)),
            None => self.other(BorrowedStrDeserializer::new(value)),
        }
    }

    fn visit_bytes<E: Error>(self, value: &[u8]) -> Result<Self::Value, E> {
        match self.find(value) {
            Some(index) => Ok(FlatIdentifier::Field(index)),
            None => self.other(BytesDeserializer::new(value)),
        }
    }

    fn visit_borrowed_bytes<E: Error>(self, value: &'de [u8]) -> Result<Self::Value, E> {
        match self.find(value) {
            Some(index) => Ok(FlatIdentifier::Field(index)),
            None => self.other(BorrowedBytesDeserializer::new(value)),
        }
    }
}

/// `deserialize_flat_identifier` with the deserializer fixed to r2cs_json's (`--serde-json`): the
/// keys of JSON are strings, and the others are read from a string node.
#[cfg_attr(all(r2cs, not(r2cs_serde_json)), r2cs_skip)]
pub fn deserialize_json_flat_identifier<'de, S: DeserializeSeed<'de>>(
    deserializer: r2cs_json::Deserializer,
    names: &'static [&'static str],
    indexes: &'static [u32],
    seed: S,
) -> Result<FlatIdentifier<S::Value>, serde_json::Error> {
    deserializer.deserialize_identifier(JsonFlatIdentifierVisitor { names, indexes, seed })
}

struct JsonFlatIdentifierVisitor<S> {
    names: &'static [&'static str],
    indexes: &'static [u32],
    seed: S,
}

#[cfg_attr(all(r2cs, not(r2cs_serde_json)), r2cs_skip)]
impl<'de, S: DeserializeSeed<'de>> Visitor<'de> for JsonFlatIdentifierVisitor<S> {
    type Value = FlatIdentifier<S::Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("field identifier")
    }

    fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
        self.visit_str(&value)
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        let mut i = 0;
        while i < self.names.len() {
            if self.names[i] == value {
                return Ok(FlatIdentifier::Field(self.indexes[i]));
            }
            i += 1;
        }
        let node = r2cs_json::Node::String(value.to_string());
        match self.seed.deserialize(r2cs_json::Deserializer::of_node(node)) {
            Ok(value) => Ok(FlatIdentifier::Other(value)),
            Err(e) => Err(E::custom(e)),
        }
    }
}
