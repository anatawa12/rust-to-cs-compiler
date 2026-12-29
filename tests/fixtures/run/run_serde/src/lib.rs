//! serde (serde_core, transpiled, in C#) with a hand-written deserializer and visitors, like those of
//! vrc-get-vpm.

use serde::de::{
    self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Unexpected, Visitor,
};
use serde::Deserialize;
use std::fmt;

#[derive(Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Number(u64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

#[derive(Debug)]
pub struct ValueError {
    message: String,
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ValueError {}

impl de::Error for ValueError {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        ValueError {
            message: msg.to_string(),
        }
    }
}

pub struct ValueDeserializer {
    value: Value,
}

impl<'de> Deserializer<'de> for ValueDeserializer {
    type Error = ValueError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ValueError> {
        match self.value {
            Value::Null => visitor.visit_unit(),
            Value::Bool(value) => visitor.visit_bool(value),
            Value::Number(value) => visitor.visit_u64(value),
            Value::String(value) => visitor.visit_string(value),
            Value::Array(values) => visitor.visit_seq(SeqDeserializer {
                values: values.into_iter(),
            }),
            Value::Object(entries) => visitor.visit_map(MapDeserializer {
                entries: entries.into_iter(),
                value: None,
            }),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ValueError> {
        match self.value {
            Value::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

struct SeqDeserializer {
    values: std::vec::IntoIter<Value>,
}

impl<'de> SeqAccess<'de> for SeqDeserializer {
    type Error = ValueError;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, ValueError> {
        match self.values.next() {
            Some(value) => seed.deserialize(ValueDeserializer { value }).map(Some),
            None => Ok(None),
        }
    }
}

struct MapDeserializer {
    entries: std::vec::IntoIter<(String, Value)>,
    value: Option<Value>,
}

impl<'de> MapAccess<'de> for MapDeserializer {
    type Error = ValueError;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, ValueError> {
        match self.entries.next() {
            Some((key, value)) => {
                self.value = Some(value);
                (seed.deserialize(ValueDeserializer {
                    value: Value::String(key),
                }))
                .map(Some)
            }
            None => Ok(None),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, ValueError> {
        match self.value.take() {
            Some(value) => seed.deserialize(ValueDeserializer { value }),
            None => Err(de::Error::custom("value is missing")),
        }
    }
}

#[cfg(not(r2cs_serde_json))]
fn from_value<'de, T: Deserialize<'de>>(value: Value) -> Result<T, ValueError> {
    T::deserialize(ValueDeserializer { value })
}

// with `--serde-json`, the deserializers are fixed to r2cs_json's, and ours are not transpiled
#[cfg(r2cs_serde_json)]
fn from_value<'de, T: Deserialize<'de>>(value: Value) -> Result<T, ValueError> {
    fn json(value: Value) -> String {
        match value {
            Value::Null => "null".to_string(),
            Value::Bool(value) => value.to_string(),
            Value::Number(value) => value.to_string(),
            Value::String(value) => format!("\"{value}\""),
            Value::Array(values) => {
                format!("[{}]", values.into_iter().map(json).collect::<Vec<_>>().join(","))
            }
            Value::Object(entries) => format!(
                "{{{}}}",
                entries.into_iter().map(|(k, v)| format!("\"{k}\":{}", json(v))).collect::<Vec<_>>().join(",")
            ),
        }
    }
    T::deserialize(r2cs_json::Deserializer::from_slice(json(value).as_bytes()))
        .map_err(|e| ValueError { message: e.to_string() })
}

fn string(value: &str) -> Value {
    Value::String(value.to_string())
}

// a visitor that rejects a value with `&self` as the expected, like those of vrc-get-vpm
#[derive(Debug, PartialEq)]
pub struct Major(u64);

struct MajorVisitor;

impl<'de> Visitor<'de> for MajorVisitor {
    type Value = Major;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a major version")
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Major, E> {
        match v {
            "1" => Ok(Major(1)),
            "2" => Ok(Major(2)),
            _ => Err(E::invalid_value(Unexpected::Str(v), &self)),
        }
    }
}

impl<'de> Deserialize<'de> for Major {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(MajorVisitor)
    }
}

// a struct read with a map visitor, skipping unknown keys
#[derive(Debug, PartialEq)]
pub struct Package {
    name: String,
    major: Option<Major>,
}

struct PackageVisitor;

impl<'de> Visitor<'de> for PackageVisitor {
    type Value = Package;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a package")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Package, A::Error> {
        let mut name = None;
        let mut major = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "name" => name = Some(map.next_value::<String>()?),
                "major" => major = map.next_value::<Option<Major>>()?,
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        match name {
            Some(name) => Ok(Package { name, major }),
            None => Err(de::Error::missing_field("name")),
        }
    }
}

impl<'de> Deserialize<'de> for Package {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(PackageVisitor)
    }
}

fn error_of<T>(result: Result<T, ValueError>) -> String {
    match result {
        Ok(_) => "ok".to_string(),
        Err(e) => e.message,
    }
}

#[cfg_attr(test, test)]
pub fn test_std_types() {
    assert!(from_value::<String>(string("text")).unwrap() == "text");
    assert!(from_value::<bool>(Value::Bool(true)).unwrap());
    assert!(from_value::<u32>(Value::Number(7)).unwrap() == 7);
    assert!(from_value::<Box<str>>(string("boxed")).unwrap().as_ref() == "boxed");
    assert!(from_value::<Option<String>>(Value::Null).unwrap().is_none());
    assert!(from_value::<Option<String>>(string("some")).unwrap().unwrap() == "some");
    let numbers = from_value::<Vec<u32>>(Value::Array(vec![Value::Number(1), Value::Number(2)]));
    assert!(numbers.unwrap() == vec![1, 2]);
}

#[cfg_attr(test, test)]
pub fn test_errors() {
    assert!(error_of(from_value::<u8>(Value::Number(300))) == (if cfg!(r2cs_serde_json) { "expected u8" } else { "invalid value: integer `300`, expected u8" }));
    assert!(error_of(from_value::<String>(Value::Bool(true))) == (if cfg!(r2cs_serde_json) { "expected a string" } else { "invalid type: boolean `true`, expected a string" }));
    assert!(error_of(from_value::<Major>(string("3"))) == (if cfg!(r2cs_serde_json) { "expected a major version" } else { "invalid value: string \"3\", expected a major version" }));
}

#[cfg_attr(test, test)]
pub fn test_visitors() {
    let package = Value::Object(vec![
        ("unknown".to_string(), Value::Array(vec![Value::Bool(false)])),
        ("name".to_string(), string("com.example")),
        ("major".to_string(), string("2")),
    ]);
    let package = from_value::<Package>(package).unwrap();
    assert!(package.name == "com.example");
    assert!(package.major == Some(Major(2)));
    let missing = Value::Object(vec![("major".to_string(), Value::Null)]);
    assert!(error_of(from_value::<Package>(missing)) == "missing field `name`");
}
