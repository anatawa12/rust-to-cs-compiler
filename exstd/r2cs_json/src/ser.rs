//! The JSON writer that the transpiled serde writes with when the transpiler fixes serde's output
//! traits (`Serializer`, `SerializeSeq`, `ser::Error`, ...) to the types of this module
//! (`--serde-json`; see CLAUDE.md). A value is serialized to a serde_json `Value`, which is then written as
//! JSON in the form of serde_json (compact, or pretty with an indent of two spaces).
//!
//! serde_json's own serializers (of a writer and of a `Value`) are not transpiled: the functions
//! that use them (`serde_json::to_string`, ..., vrc-get's `to_vec_pretty_os_eol`) are replaced by
//! those of this module (`r2cs_cs` of `r2cs-attrs-json.toml`).
//!
//! Nothing that vrc-get serializes fails, so in C# the methods of `Serialize` and serde's output traits
//! return the values, not a `Result` (`r2cs_unwrapped`). An error (a key of a map that is not a
//! string) is thrown, as a panic is.

use crate::{Deserializer, Items, Name, Object, Value};
use serde_core::ser::{self, Error as _, Serialize};
pub use serde_json::Error;

/// The entries that a flattened value (`#[serde(flatten)]`) is serialized into.
type Flat<'a> = Option<&'a mut Object>;

/// The serializer of a value to a `Value`, or of a flattened value (`#[serde(flatten)]`, serde's
/// `FlatMapSerializer`) into the entries of the map of its struct (then the node is null).
pub struct Serializer<'a> {
    flat: Flat<'a>,
}

/// The elements of a sequence, a tuple and a tuple struct.
pub struct Seq<'a> {
    items: Items,
    flat: Flat<'a>,
}

/// The elements of a tuple variant.
pub struct TupleVariant<'a> {
    variant: &'static str,
    items: Items,
    flat: Flat<'a>,
}

/// The entries of a map and a struct.
pub struct Map<'a> {
    entries: Object,
    key: Option<Name>,
    flat: Flat<'a>,
}

/// The fields of a struct variant.
pub struct StructVariant<'a> {
    variant: &'static str,
    entries: Object,
    flat: Flat<'a>,
}

impl<'a> Serializer<'a> {
    /// The serializer of a flattened field into the map of its struct (serde's
    /// `FlatMapSerializer(map)`).
    pub fn flat(map: &'a mut Map<'_>) -> Self {
        Serializer { flat: Some(&mut map.entries) }
    }
}

/// The node, or for a flattened value, null with its entries added to the map.
#[cfg_attr(r2cs, r2cs_unwrapped)]
fn done(flat: Flat<'_>, node: Value) -> Result<Value, Error> {
    match (flat, node) {
        (None, node) => Ok(node),
        (Some(entries), Value::Object(more)) => {
            extend(entries, more);
            Ok(Value::Null)
        }
        (Some(_), Value::Null) => Ok(Value::Null),
        (Some(_), _) => Err(Error::custom("can only flatten structs and maps")),
    }
}

#[cfg_attr(r2cs, r2cs_unwrapped)]
fn value_of<T: ?Sized + Serialize>(value: &T) -> Result<Value, Error> {
    value.serialize(Serializer { flat: None })
}

fn variant_node(variant: &'static str, value: Value) -> Value {
    let mut entries = Object::new();
    add(&mut entries, Name(variant), value);
    Value::Object(entries)
}

#[cfg_attr(r2cs, r2cs_cs = "{value}")]
fn of_bool(value: bool) -> Value {
    value.into()
}

#[cfg_attr(r2cs, r2cs_cs = "{value}")]
fn of_i64(value: i64) -> Value {
    value.into()
}

/// (a larger one than an `i64` is a float in C#)
#[cfg_attr(r2cs, r2cs_cs = "{value} <= long.MaxValue ? (object)(long){value} : (double){value}")]
fn of_u64(value: u64) -> Value {
    value.into()
}

/// The non-finite ones are null, as in serde_json.
#[cfg_attr(r2cs, r2cs_cs = "double.IsNaN({value}) || double.IsInfinity({value}) ? null! : {value}")]
fn of_f64(value: f64) -> Value {
    value.into()
}

#[cfg_attr(r2cs, r2cs_cs = "{value}.ToString()")]
fn of_str(value: &str) -> Value {
    value.into()
}

#[cfg_attr(r2cs, r2cs_cs = "{entries}.Add({key}, {value})")]
fn add(entries: &mut Object, key: Name, value: Value) {
    entries.insert(key.0.to_string(), value);
}

#[cfg_attr(r2cs, r2cs_cs = "{entries}.Obj.AddRange({more}.Obj)")]
fn extend(entries: &mut Object, more: Object) {
    entries.extend(more);
}

/// The value itself in C#: what is serialized is not changed before it is written.
#[cfg_attr(r2cs, r2cs_cs = "{value}")]
fn share(value: &Value) -> Value {
    value.clone()
}

#[cfg_attr(r2cs, r2cs_cs = "{value}")]
fn share_map(value: &Object) -> Value {
    Value::Object(value.clone())
}

impl<'a> ser::Serializer for Serializer<'a> {
    type Ok = Value;
    type Error = Error;
    type SerializeSeq = Seq<'a>;
    type SerializeTuple = Seq<'a>;
    type SerializeTupleStruct = Seq<'a>;
    type SerializeTupleVariant = TupleVariant<'a>;
    type SerializeMap = Map<'a>;
    type SerializeStruct = Map<'a>;
    type SerializeStructVariant = StructVariant<'a>;

    fn serialize_bool(self, v: bool) -> Result<Value, Error> {
        done(self.flat, of_bool(v))
    }

    fn serialize_i8(self, v: i8) -> Result<Value, Error> {
        done(self.flat, of_i64(v as i64))
    }

    fn serialize_i16(self, v: i16) -> Result<Value, Error> {
        done(self.flat, of_i64(v as i64))
    }

    fn serialize_i32(self, v: i32) -> Result<Value, Error> {
        done(self.flat, of_i64(v as i64))
    }

    fn serialize_i64(self, v: i64) -> Result<Value, Error> {
        done(self.flat, of_i64(v))
    }

    fn serialize_u8(self, v: u8) -> Result<Value, Error> {
        done(self.flat, of_u64(v as u64))
    }

    fn serialize_u16(self, v: u16) -> Result<Value, Error> {
        done(self.flat, of_u64(v as u64))
    }

    fn serialize_u32(self, v: u32) -> Result<Value, Error> {
        done(self.flat, of_u64(v as u64))
    }

    fn serialize_u64(self, v: u64) -> Result<Value, Error> {
        done(self.flat, of_u64(v))
    }

    fn serialize_f32(self, v: f32) -> Result<Value, Error> {
        done(self.flat, of_f64(v as f64))
    }

    fn serialize_f64(self, v: f64) -> Result<Value, Error> {
        done(self.flat, of_f64(v))
    }

    fn serialize_char(self, v: char) -> Result<Value, Error> {
        done(self.flat, of_str(&v.to_string()))
    }

    fn serialize_str(self, v: &str) -> Result<Value, Error> {
        done(self.flat, of_str(v))
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<Value, Error> {
        let mut items = Items::new();
        for &b in v {
            items.push(of_u64(b as u64));
        }
        done(self.flat, items.into_value())
    }

    fn serialize_none(self) -> Result<Value, Error> {
        done(self.flat, Value::Null)
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<Value, Error> {
        done(self.flat, value_of(value)?)
    }

    fn serialize_unit(self) -> Result<Value, Error> {
        done(self.flat, Value::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Value, Error> {
        done(self.flat, Value::Null)
    }

    fn serialize_unit_variant(self, _name: &'static str, _index: u32, variant: &'static str) -> Result<Value, Error> {
        done(self.flat, of_str(variant))
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _name: &'static str, value: &T) -> Result<Value, Error> {
        done(self.flat, value_of(value)?)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Value, Error> {
        done(self.flat, variant_node(variant, value_of(value)?))
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Seq<'a>, Error> {
        Ok(Seq { items: Items::new(), flat: self.flat })
    }

    fn collect_seq<I: IntoIterator<Item: Serialize>>(self, iter: I) -> Result<Value, Error> {
        let mut items = Items::new();
        for item in iter {
            items.push(value_of(&item)?);
        }
        done(self.flat, items.into_value())
    }

    fn collect_map<K: Serialize, V: Serialize, I: IntoIterator<Item = (K, V)>>(self, iter: I) -> Result<Value, Error> {
        let mut entries = Object::new();
        for (key, value) in iter {
            add(&mut entries, key_of(&key)?, value_of(&value)?);
        }
        done(self.flat, Value::Object(entries))
    }

    fn serialize_tuple(self, _len: usize) -> Result<Seq<'a>, Error> {
        Ok(Seq { items: Items::new(), flat: self.flat })
    }

    fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<Seq<'a>, Error> {
        Ok(Seq { items: Items::new(), flat: self.flat })
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<TupleVariant<'a>, Error> {
        Ok(TupleVariant { variant, items: Items::new(), flat: self.flat })
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Map<'a>, Error> {
        Ok(Map { entries: Object::new(), key: None, flat: self.flat })
    }

    fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Map<'a>, Error> {
        Ok(Map { entries: Object::new(), key: None, flat: self.flat })
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<StructVariant<'a>, Error> {
        Ok(StructVariant { variant, entries: Object::new(), flat: self.flat })
    }
}

impl ser::SerializeSeq for Seq<'_> {
    type Ok = Value;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(value_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        done(self.flat, self.items.into_value())
    }
}

impl ser::SerializeTuple for Seq<'_> {
    type Ok = Value;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(value_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        done(self.flat, self.items.into_value())
    }
}

impl ser::SerializeTupleStruct for Seq<'_> {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(value_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        done(self.flat, self.items.into_value())
    }
}

impl ser::SerializeTupleVariant for TupleVariant<'_> {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(value_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        done(self.flat, variant_node(self.variant, self.items.into_value()))
    }
}

/// The key of an entry of a map: a string, or a number or a bool as a string (serde_json's
/// `MapKeySerializer`).
#[cfg_attr(r2cs, r2cs_unwrapped)]
fn key_of<T: ?Sized + Serialize>(key: &T) -> Result<Name, Error> {
    let key = value_of(key)?;
    if is_key(&key) { Ok(key_text(key)) } else { Err(Error::custom("key must be a string")) }
}

#[cfg_attr(r2cs, r2cs_cs = "{value} is string or long or double or bool")]
fn is_key(value: &Value) -> bool {
    value.is_string() || value.is_number() || value.is_boolean()
}

#[cfg_attr(r2cs, r2cs_cs = "{value} as string ?? Anatawa12.SimpleJson.JsonWriter.Write({value})")]
fn key_text(value: Value) -> Name {
    match value {
        Value::String(_) => Name::of(value),
        _ => Name(Box::leak(value.to_string().into_boxed_str())),
    }
}

impl ser::SerializeMap for Map<'_> {
    type Ok = Value;
    type Error = Error;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Error> {
        self.key = Some(key_of(key)?);
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        let key = self.key.take().expect("serialize_value called before serialize_key");
        add(&mut self.entries, key, value_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        done(self.flat, Value::Object(self.entries))
    }
}

impl ser::SerializeStruct for Map<'_> {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Result<(), Error> {
        add(&mut self.entries, Name(key), value_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        done(self.flat, Value::Object(self.entries))
    }
}

impl ser::SerializeStructVariant for StructVariant<'_> {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Result<(), Error> {
        add(&mut self.entries, Name(key), value_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        done(self.flat, variant_node(self.variant, Value::Object(self.entries)))
    }
}

#[cfg_attr(r2cs, r2cs_cs = "(crt_Alloc.mod_String.s_String)Anatawa12.SimpleJson.JsonWriter.Write({value})")]
fn write(value: &Value) -> String {
    serde_json::to_string(value).unwrap()
}

#[cfg_attr(r2cs, r2cs_cs = "(crt_Alloc.mod_String.s_String)Anatawa12.SimpleJson.JsonWriter.WritePretty({value}, \"\\n\")")]
fn write_pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap()
}

#[cfg_attr(r2cs, r2cs_cs = "(crt_Alloc.mod_String.s_String)Anatawa12.SimpleJson.JsonWriter.WritePretty({value}, System.Environment.NewLine)")]
fn write_pretty_os_eol(value: &Value) -> String {
    write_pretty(value).replace("\n", if cfg!(windows) { "\r\n" } else { "\n" })
}

/// The value as compact JSON (`serde_json::to_string`).
pub fn to_string<T: ?Sized + Serialize>(value: &T) -> Result<String, Error> {
    Ok(write(&value_of(value)?))
}

/// The value as pretty JSON (`serde_json::to_string_pretty`).
pub fn to_string_pretty<T: ?Sized + Serialize>(value: &T) -> Result<String, Error> {
    Ok(write_pretty(&value_of(value)?))
}

/// The value as compact JSON (`serde_json::to_vec`).
pub fn to_vec<T: ?Sized + Serialize>(value: &T) -> Result<Vec<u8>, Error> {
    to_string(value).map(String::into_bytes)
}

/// The value as pretty JSON (`serde_json::to_vec_pretty`).
pub fn to_vec_pretty<T: ?Sized + Serialize>(value: &T) -> Result<Vec<u8>, Error> {
    to_string_pretty(value).map(String::into_bytes)
}

/// The value as pretty JSON with the line ending of the OS (vrc-get's `to_vec_pretty_os_eol`).
pub fn to_vec_pretty_os_eol<T: ?Sized + Serialize>(value: &T) -> std::io::Result<Vec<u8>> {
    let value = value_of(value)?;
    Ok(write_pretty_os_eol(&value).into_bytes())
}

/// The value as a serde_json `Value` (`serde_json::to_value`).
pub fn to_value<T: Serialize>(value: T) -> Result<serde_json::Value, Error> {
    Ok(Deserializer::owned(value_of(&value)?))
}

/// `Serialize` of serde_json's `Value` (without serializing its parts one by one).
#[cfg_attr(r2cs, r2cs_unwrapped)]
pub fn serialize_value(value: &serde_json::Value, serializer: Serializer<'_>) -> Result<Value, Error> {
    done(serializer.flat, share(value))
}

/// `Serialize` of serde_json's `Map`.
#[cfg_attr(r2cs, r2cs_unwrapped)]
pub fn serialize_map(map: &serde_json::Map<String, serde_json::Value>, serializer: Serializer<'_>) -> Result<Value, Error> {
    done(serializer.flat, share_map(map))
}

/// `Display` of serde_json's `Value`: compact, or pretty with `{:#}`.
pub fn fmt_value(value: &serde_json::Value, f: &mut core::fmt::Formatter) -> core::fmt::Result {
    f.write_str(&if f.alternate() { write_pretty(value) } else { write(value) })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn same_as_serde_json() {
        let values = [
            json!(null),
            json!([]),
            json!({}),
            json!({"a": [1, -2, 1.5, 1e21, "x\"\\\n\u{1}é"], "b": {"c": true, "d": []}, "e": {}}),
            json!([[1], {"k": null}]),
        ];
        for value in &values {
            assert_eq!(super::to_string(value).unwrap(), serde_json::to_string(value).unwrap());
            assert_eq!(super::to_string_pretty(value).unwrap(), serde_json::to_string_pretty(value).unwrap());
            assert_eq!(value.to_string(), {
                let mut s = String::new();
                core::fmt::Write::write_fmt(&mut s, format_args!("{}", Fmt(value))).unwrap();
                s
            });
        }
        let map: std::collections::BTreeMap<u32, bool> = [(1, true), (2, false)].into();
        assert_eq!(super::to_string(&map).unwrap(), serde_json::to_string(&map).unwrap());
        assert_eq!(super::to_string(&Some(1.0f64)).unwrap(), "1.0");
        assert_eq!(super::to_string(&f64::NAN).unwrap(), "null");
        assert_eq!(super::to_value(&map).unwrap(), serde_json::to_value(&map).unwrap());
    }

    #[test]
    fn flat() {
        use serde_core::ser::{SerializeMap, Serializer as _};
        let mut map = super::Serializer { flat: None }.serialize_map(None).unwrap();
        map.serialize_entry("a", &1).unwrap();
        let rest = json!({"b": 2, "c": [3]});
        assert!(matches!(serde_core::Serialize::serialize(&rest, super::Serializer::flat(&mut map)), Ok(crate::Value::Null)));
        assert!(serde_core::Serialize::serialize(&1, super::Serializer::flat(&mut map)).is_err());
        assert_eq!(map.end().unwrap(), json!({"a": 1, "b": 2, "c": [3]}));
    }

    struct Fmt<'a>(&'a serde_json::Value);

    impl core::fmt::Display for Fmt<'_> {
        fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
            super::fmt_value(self.0, f)
        }
    }
}
