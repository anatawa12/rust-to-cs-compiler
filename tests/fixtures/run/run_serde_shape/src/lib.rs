//! The shape of the traits of serde (Deserializer / Visitor / MapAccess with associated types),
//! as exserde_core will have them, and hand-written impls like those of vrc-get-vpm.

use std::marker::PhantomData;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    String(String),
    Object(Vec<(String, Value)>),
}

pub mod de {
    use std::marker::PhantomData;

    pub trait Error: Sized {
        fn custom(message: &str) -> Self;
    }

    pub trait Deserialize<'de>: Sized {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error>;
    }

    pub trait DeserializeSeed<'de>: Sized {
        type Value;
        fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error>;
    }

    impl<'de, T: Deserialize<'de>> DeserializeSeed<'de> for PhantomData<T> {
        type Value = T;
        fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<T, D::Error> {
            T::deserialize(deserializer)
        }
    }

    pub trait Deserializer<'de>: Sized {
        type Error: Error;

        fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error>;

        fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            self.deserialize_any(visitor)
        }

        fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            self.deserialize_any(visitor)
        }
    }

    pub trait Visitor<'de>: Sized {
        type Value;

        fn expecting(&self) -> String;

        fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
            let _ = value;
            Err(E::custom(&format!("invalid type: bool, expected {}", self.expecting())))
        }

        fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
            let _ = value;
            Err(E::custom(&format!("invalid type: string, expected {}", self.expecting())))
        }

        fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
            self.visit_str(&value)
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            let _ = map;
            Err(A::Error::custom(&format!("invalid type: map, expected {}", self.expecting())))
        }
    }

    pub trait MapAccess<'de> {
        type Error: Error;

        fn next_key_seed<K: DeserializeSeed<'de>>(
            &mut self,
            seed: K,
        ) -> Result<Option<K::Value>, Self::Error>;

        fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Self::Error>;

        fn next_key<K: Deserialize<'de>>(&mut self) -> Result<Option<K>, Self::Error> {
            self.next_key_seed(PhantomData)
        }

        fn next_value<V: Deserialize<'de>>(&mut self) -> Result<V, Self::Error> {
            self.next_value_seed(PhantomData)
        }
    }
}

use de::{Deserialize, DeserializeSeed, Deserializer, Error, MapAccess, Visitor};

// the deserializer of a Value, like serde_json::Value's

#[derive(Debug, PartialEq)]
pub struct ValueError {
    message: String,
}

impl Error for ValueError {
    fn custom(message: &str) -> Self {
        ValueError { message: message.to_string() }
    }
}

pub struct ValueDeserializer {
    value: Value,
}

impl<'de> Deserializer<'de> for ValueDeserializer {
    type Error = ValueError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ValueError> {
        match self.value {
            Value::Null => Err(ValueError::custom("null is not supported")),
            Value::Bool(value) => visitor.visit_bool(value),
            Value::String(value) => visitor.visit_string(value),
            Value::Object(entries) => visitor.visit_map(MapDeserializer {
                entries: entries.into_iter(),
                value: None,
            }),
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
                seed.deserialize(ValueDeserializer { value: Value::String(key) }).map(Some)
            }
            None => Ok(None),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, ValueError> {
        let value = self.value.take().unwrap_or(Value::Null);
        seed.deserialize(ValueDeserializer { value })
    }
}

pub fn from_value<'de, T: Deserialize<'de>>(value: Value) -> Result<T, ValueError> {
    T::deserialize(ValueDeserializer { value })
}

// impls for builtin types, as exserde_core will have them

struct StringVisitor;

impl<'de> Visitor<'de> for StringVisitor {
    type Value = String;

    fn expecting(&self) -> String {
        "a string".to_string()
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<String, E> {
        Ok(value.to_string())
    }
}

impl<'de> Deserialize<'de> for String {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
        deserializer.deserialize_str(StringVisitor)
    }
}

struct BoolVisitor;

impl<'de> Visitor<'de> for BoolVisitor {
    type Value = bool;

    fn expecting(&self) -> String {
        "a boolean".to_string()
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<bool, E> {
        Ok(value)
    }
}

impl<'de> Deserialize<'de> for bool {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
        deserializer.deserialize_any(BoolVisitor)
    }
}

// hand-written impls like those of vrc-get-vpm

/// Like YankState: `false`, `true` or a reason.
#[derive(Debug, PartialEq)]
pub enum Yank {
    No,
    Yes,
    Reason(String),
}

struct YankVisitor;

impl<'de> Visitor<'de> for YankVisitor {
    type Value = Yank;

    fn expecting(&self) -> String {
        "a boolean or a reason".to_string()
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Yank, E> {
        Ok(if value { Yank::Yes } else { Yank::No })
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Yank, E> {
        Ok(Yank::Reason(value.to_string()))
    }
}

impl<'de> Deserialize<'de> for Yank {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Yank, D::Error> {
        deserializer.deserialize_any(YankVisitor)
    }
}

/// A struct read with visit_map, like RemoteRepository.
#[derive(Debug, PartialEq)]
pub struct Package {
    name: String,
    yank: Yank,
}

struct PackageVisitor<T> {
    // a generic visitor, like the visitors with PhantomData of serde
    marker: PhantomData<T>,
}

impl<'de, T: Deserialize<'de>> Visitor<'de> for PackageVisitor<T> {
    type Value = (String, Option<T>);

    fn expecting(&self) -> String {
        "a package".to_string()
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut name = None;
        let mut extra = None;
        while let Some(key) = map.next_key::<String>()? {
            if key == "name" {
                name = Some(map.next_value::<String>()?);
            } else {
                extra = Some(map.next_value::<T>()?);
            }
        }
        match name {
            Some(name) => Ok((name, extra)),
            None => Err(A::Error::custom("missing field `name`")),
        }
    }
}

impl<'de> Deserialize<'de> for Package {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Package, D::Error> {
        let (name, yank) = deserializer.deserialize_map(PackageVisitor::<Yank> { marker: PhantomData })?;
        Ok(Package { name, yank: yank.unwrap_or(Yank::No) })
    }
}

fn string(value: &str) -> Value {
    Value::String(value.to_string())
}

#[cfg_attr(test, test)]
pub fn test_builtin() {
    assert!(from_value::<String>(string("abc")) == Ok("abc".to_string()));
    assert!(from_value::<bool>(Value::Bool(true)) == Ok(true));
    assert!(
        from_value::<bool>(string("abc"))
            == Err(ValueError { message: "invalid type: string, expected a boolean".to_string() })
    );
}

#[cfg_attr(test, test)]
pub fn test_any() {
    assert!(from_value::<Yank>(Value::Bool(false)) == Ok(Yank::No));
    assert!(from_value::<Yank>(Value::Bool(true)) == Ok(Yank::Yes));
    assert!(from_value::<Yank>(string("broken")) == Ok(Yank::Reason("broken".to_string())));
}

#[cfg_attr(test, test)]
pub fn test_map() {
    let value = Value::Object(vec![
        ("name".to_string(), string("pkg")),
        ("yanked".to_string(), Value::Bool(true)),
    ]);
    assert!(from_value::<Package>(value) == Ok(Package { name: "pkg".to_string(), yank: Yank::Yes }));

    let value = Value::Object(vec![("yanked".to_string(), string("old"))]);
    assert!(
        from_value::<Package>(value)
            == Err(ValueError { message: "missing field `name`".to_string() })
    );
    assert!(
        from_value::<Package>(Value::Bool(true))
            == Err(ValueError { message: "invalid type: bool, expected a package".to_string() })
    );
}
