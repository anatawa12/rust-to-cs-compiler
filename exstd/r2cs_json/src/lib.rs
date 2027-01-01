//! The JSON reader that the transpiled serde reads with when the transpiler fixes serde's input
//! traits (`Deserializer`, `MapAccess`, `de::Error`, ...) to the types of this crate (`--serde-json`
//! of the transpiler; see CLAUDE.md). In C#, the `Deserialize` impls then call these types without
//! witnesses, and serde_json's own deserializers (of a slice and of a `Value`) are not transpiled.
//!
//! The input is parsed into a serde_json `Value` first, which is a value of SimpleJson in C#
//! (`dotnet/r2CsRuntime/SimpleJson`; `r2cs-attrs-json.toml`): null, `bool`, `long`, `double`,
//! `string`, `List<object>` or `JsonObj`. In Rust it is the real one, and the functions with
//! `r2cs_cs` are where the two differ.
//!
//! The other deserializers that vrc-get passes to a `Deserialize` impl (a `&Value`,
//! `serde_value::Value`, ...) are converted to a [`Deserializer`] by the transpiler (the
//! `r2cs_to_fixed` attribute of `r2cs-attrs-json.toml`).
//!
//! The errors have a short message without the path, the position and the value read. Which one of
//! the values of a duplicate key is read is not specified.
#![cfg_attr(r2cs, r2cs_name_override = "crt_R2csJson")]

use serde_core::de::{self, Deserialize, DeserializeSeed, Error as _, Visitor};
pub use serde_json::Error;
use serde_json::Value;
use indexmap::IndexMap;
use std::collections::HashMap;
use std::hash::Hash;

pub mod ser;

type Object = serde_json::Map<String, Value>;

/// A C# `string`: a name that the transpiler writes as a C# literal, or the text of a JSON string.
#[cfg_attr(r2cs, r2cs_cs_type = "string", r2cs_cs = "{0}")]
pub struct Name(pub &'static str);

impl Name {
    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    fn into_string(self) -> String {
        self.0.to_string()
    }

    /// The text of a JSON string.
    #[cfg_attr(r2cs, r2cs_cs = "(string){value}")]
    fn of(value: Value) -> Name {
        match value {
            Value::String(s) => Name(Box::leak(s.into_boxed_str())),
            _ => unreachable!(),
        }
    }

    /// The key of an entry of the object.
    #[cfg_attr(r2cs, r2cs_cs = "{object}.Obj[(int){index}].Item1")]
    fn of_key(object: &Object, index: usize) -> Name {
        Name(Box::leak(object.keys().nth(index).unwrap().clone().into_boxed_str()))
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    fn into_value(self) -> Value {
        Value::String(self.0.to_string())
    }
}

/// The value of an entry of the object (not a copy in C#).
#[cfg_attr(r2cs, r2cs_cs = "{object}.Obj[(int){index}].Item2")]
fn value_at(object: &Object, index: usize) -> Value {
    object.values().nth(index).unwrap().clone()
}

/// The items of an array: a `List<object>` in C#, not a `Vec`.
#[cfg_attr(r2cs, r2cs_cs_type = "System.Collections.Generic.List<object>")]
pub struct Items(Vec<Value>);

impl Items {
    #[cfg_attr(r2cs, r2cs_cs = "new System.Collections.Generic.List<object>()")]
    fn new() -> Self {
        Items(Vec::new())
    }

    #[cfg_attr(r2cs, r2cs_cs = "(System.Collections.Generic.List<object>){value}")]
    fn of(value: Value) -> Self {
        match value {
            Value::Array(items) => Items(items),
            _ => unreachable!(),
        }
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    fn into_value(self) -> Value {
        Value::Array(self.0)
    }

    #[cfg_attr(r2cs, r2cs_cs = "(usize){self}.Count")]
    fn len(&self) -> usize {
        self.0.len()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}[(int){index}]")]
    fn at(&self, index: usize) -> Value {
        self.0[index].clone()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.Add({value})")]
    fn push(&mut self, value: Value) {
        self.0.push(value);
    }
}

#[cfg_attr(r2cs, r2cs_cs = "(Anatawa12.SimpleJson.JsonObj){value}")]
fn object_of(value: Value) -> Object {
    match value {
        Value::Object(object) => object,
        _ => unreachable!(),
    }
}

#[cfg_attr(r2cs, r2cs_cs = "new Anatawa12.SimpleJson.JsonException(\"expected \" + {expected})")]
fn expected(expected: Name) -> Error {
    Error::custom(format_args!("expected {}", expected.0))
}

/// The error of a value that a visitor does not take (`Error::invalid_type`, `invalid_value`),
/// without the value.
pub fn unexpected(expected: &dyn de::Expected) -> Error {
    Error::custom(format!("expected {expected}"))
}

#[cfg_attr(r2cs, r2cs_cs = "new Anatawa12.SimpleJson.JsonException({what} + \" `\" + {name} + \"`\")")]
fn error_of_name(what: Name, name: Name) -> Error {
    Error::custom(format_args!("{} `{}`", what.0, name.0))
}

/// The deserializer of a JSON value.
pub struct Deserializer {
    value: Value,
    /// the input failed to parse, or the field is missing (`missing`)
    error: Option<Error>,
    /// a missing field (serde's `MissingFieldDeserializer`): `None` for an `Option`
    missing: bool,
    /// an optional field that fails to be read is its default (vrc-get's `LooseManifest`, which
    /// is read by the code of the strict manifest; see `r2cs-attrs-json.toml`)
    lenient: bool,
}

impl Deserializer {
    /// The deserializer of the value (a `&Value` in C# too: it is not changed).
    pub fn of_value(value: Value) -> Self {
        Self { value, error: None, missing: false, lenient: false }
    }

    /// The deserializer of the JSON input (serde_json's `Deserializer::from_slice`, whose type is
    /// this one with `--serde-json`).
    pub fn from_slice(input: &[u8]) -> Self {
        match parse(input) {
            Ok(value) => Self::of_value(value),
            Err(e) => Self { value: Value::Null, error: Some(e), missing: false, lenient: false },
        }
    }

    /// With the leniency of the deserializer that the value is from.
    pub fn lenient(mut self, lenient: bool) -> Self {
        self.lenient = lenient;
        self
    }

    /// The deserializer of a missing field (serde's `MissingFieldDeserializer`).
    pub fn missing(field: Name) -> Self {
        Self {
            value: Value::Null,
            error: Some(error_of_name(Name("missing field"), field)),
            missing: true,
            lenient: false,
        }
    }
}

/// The kinds of the value and the values of them, for the calls of `deserialize_*` that the
/// transpiler writes as direct calls of the methods of the visitor (`src/codegen/serde_visit.rs`).
impl Deserializer {
    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value == null && {self}.f_error.m_IsNone()")]
    pub fn is_null(&self) -> bool {
        self.value.is_null() && self.error.is_none()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value is bool")]
    pub fn is_bool(&self) -> bool {
        self.value.is_boolean()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value is long and >= 0")]
    pub fn is_u64(&self) -> bool {
        self.value.is_u64()
    }

    /// A negative integer.
    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value is long and < 0")]
    pub fn is_i64(&self) -> bool {
        self.value.is_i64() && !self.value.is_u64()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value is double")]
    pub fn is_f64(&self) -> bool {
        self.value.is_f64()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value is string")]
    pub fn is_string(&self) -> bool {
        self.value.is_string()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value is System.Collections.Generic.List<object>")]
    pub fn is_seq(&self) -> bool {
        self.value.is_array()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_value is Anatawa12.SimpleJson.JsonObj")]
    pub fn is_map(&self) -> bool {
        self.value.is_object()
    }

    // the values, after the tests above

    #[cfg_attr(r2cs, r2cs_cs = "(bool){self}.f_value")]
    pub fn take_bool(self) -> bool {
        self.value.as_bool().unwrap()
    }

    #[cfg_attr(r2cs, r2cs_cs = "(ulong)(long){self}.f_value")]
    pub fn take_u64(self) -> u64 {
        self.value.as_u64().unwrap()
    }

    #[cfg_attr(r2cs, r2cs_cs = "(long){self}.f_value")]
    pub fn take_i64(self) -> i64 {
        self.value.as_i64().unwrap()
    }

    #[cfg_attr(r2cs, r2cs_cs = "(double){self}.f_value")]
    pub fn take_f64(self) -> f64 {
        self.value.as_f64().unwrap()
    }

    pub fn take_string(self) -> String {
        Name::of(self.value).into_string()
    }

    /// In Rust (the tests), the string is leaked.
    #[cfg_attr(r2cs, r2cs_cs = "(string){self}.f_value")]
    pub fn take_str(self) -> &'static str {
        Name::of(self.value).0
    }

    pub fn take_seq(self) -> SeqAccess {
        SeqAccess { items: Items::of(self.value), index: 0 }
    }

    pub fn take_map(self) -> MapAccess {
        MapAccess { entries: object_of(self.value), index: 0 }
    }

    /// The error for a value that the reader does not take: of another type than `expected`, or
    /// that of the input.
    pub fn invalid(self, expected: Name) -> Error {
        match self.error {
            Some(e) => e,
            None => self::expected(expected),
        }
    }
}

/// `deserialize` of the types of std, in place of their visitors (`r2cs-attrs-json.toml`).
impl Deserializer {
    pub fn read_bool(self) -> Result<bool, Error> {
        if self.is_bool() { Ok(self.take_bool()) } else { Err(self.invalid(Name("a boolean"))) }
    }

    pub fn read_string(self) -> Result<String, Error> {
        if self.is_string() { Ok(self.take_string()) } else { Err(self.invalid(Name("a string"))) }
    }

    pub fn read_str(self) -> Result<&'static str, Error> {
        if self.is_string() { Ok(self.take_str()) } else { Err(self.invalid(Name("a string"))) }
    }

    pub fn read_option<'de, T: Deserialize<'de>>(self) -> Result<Option<T>, Error> {
        if self.missing || self.is_null() { Ok(None) } else { T::deserialize(self).map(Some) }
    }

    pub fn read_vec<'de, T: Deserialize<'de>>(self) -> Result<Vec<T>, Error> {
        if !self.is_seq() {
            return Err(self.invalid(Name("a sequence")));
        }
        let items = Items::of(self.value);
        let mut values = Vec::new();
        for index in 0..items.len() {
            values.push(T::deserialize(Self::of_value(items.at(index)))?);
        }
        Ok(values)
    }

    /// `deserialize` of `HashMap` (serde's visitor is generic over `Deserialize`, which a witness
    /// struct cannot take).
    pub fn read_hash_map<'de, K, V>(self) -> Result<HashMap<K, V>, Error>
    where
        K: Deserialize<'de> + Eq + Hash,
        V: Deserialize<'de>,
    {
        if !self.is_map() {
            return Err(self.invalid(Name("a map")));
        }
        let entries = object_of(self.value);
        let mut map = HashMap::new();
        for index in 0..entries.len() {
            let key = K::deserialize(Self::of_value(Name::of_key(&entries, index).into_value()))?;
            map.insert(key, V::deserialize(Self::of_value(value_at(&entries, index)))?);
        }
        Ok(map)
    }

    /// `deserialize` of `IndexMap` (see `read_hash_map`).
    pub fn read_index_map<'de, K, V>(self) -> Result<IndexMap<K, V>, Error>
    where
        K: Deserialize<'de> + Eq + Hash,
        V: Deserialize<'de>,
    {
        if !self.is_map() {
            return Err(self.invalid(Name("a map")));
        }
        let entries = object_of(self.value);
        let mut map = IndexMap::new();
        for index in 0..entries.len() {
            let key = K::deserialize(Self::of_value(Name::of_key(&entries, index).into_value()))?;
            map.insert(key, V::deserialize(Self::of_value(value_at(&entries, index)))?);
        }
        Ok(map)
    }

    /// serde_json's `Value` (a copy in C#, where `of_value` does not copy a `&Value`).
    #[cfg_attr(r2cs, r2cs_cs = "Anatawa12.SimpleJson.JsonValue.Clone({value})")]
    pub(crate) fn owned(value: Value) -> Value {
        value
    }

    /// `deserialize` of serde_json's `Value`.
    pub fn read_value(self) -> Result<Value, Error> {
        match self.error {
            Some(e) => Err(e),
            None => Ok(Self::owned(self.value)),
        }
    }

    /// `deserialize` of serde_json's `Map`.
    pub fn read_map(self) -> Result<Object, Error> {
        if self.is_map() { Ok(object_of(Self::owned(self.value))) } else { Err(self.invalid(Name("a map"))) }
    }
}

/// The entries of an object that a struct is read from, by the `Deserialize` impls that the
/// transpiler writes for `#[derive(Deserialize)]` (`src/codegen/serde_derive_json.rs`) in place of
/// serde_derive's visitor: each field takes its entry (`value`).
pub struct Fields {
    entries: Object,
    lenient: bool,
}

impl Deserializer {
    /// The entries of the object of a struct (an error for another value).
    pub fn fields(self) -> Result<Fields, Error> {
        if !self.is_map() {
            return Err(self.invalid(Name("an object")));
        }
        Ok(Fields { entries: Fields::copy(object_of(self.value)), lenient: self.lenient })
    }

    /// The variant of an externally tagged enum: a string, or an object of one entry.
    pub fn variant(self) -> Result<Variant, Error> {
        if self.is_string() {
            return Ok(Variant { name: Name::of(self.value), value: Value::Null, unit: true });
        }
        if self.is_map() {
            let entries = object_of(self.value);
            if entries.len() == 1 {
                return Ok(Variant { name: Name::of_key(&entries, 0), value: value_at(&entries, 0), unit: false });
            }
            return Err(expected(Name("map with a single key")));
        }
        Err(self.invalid(Name("string or map")))
    }

    /// The elements of the array of a tuple struct of the number of fields.
    pub fn elements(self, len: usize) -> Result<Elements, Error> {
        if !self.is_seq() {
            return Err(self.invalid(Name("an array")));
        }
        let items = Items::of(self.value);
        if items.len() != len {
            return Err(expected(Name("an array of another length")));
        }
        Ok(Elements { items, index: 0 })
    }
}

impl Fields {
    /// The entries, for the fields to take (in C#, those of the object are not changed).
    #[cfg_attr(r2cs, r2cs_cs = "new Anatawa12.SimpleJson.JsonObj({entries})")]
    fn copy(entries: Object) -> Object {
        entries
    }

    /// Whether the object has an entry of the field.
    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_entries.TryGet({name}, out _)")]
    pub fn contains(&self, name: Name) -> bool {
        self.entries.contains_key(name.0)
    }

    /// Takes the entry of another name of the field, if it has none of its name.
    pub fn alias(&mut self, name: Name, alias: Name) {
        if !self.contains(Self::same(&name)) && self.contains(Self::same(&alias)) {
            let value = self.value(alias).value;
            self.put(name, value);
        }
    }

    #[cfg_attr(r2cs, r2cs_cs = "{name}")]
    fn same(name: &Name) -> Name {
        Name(name.0)
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.f_entries.Add({name}, {value})")]
    fn put(&mut self, name: Name, value: Value) {
        self.entries.insert(name.0.to_string(), value);
    }

    /// The deserializer of the field: a missing field (`None` of an `Option`, a `missing field`
    /// error of the others) without an entry.
    #[cfg_attr(
        r2cs,
        r2cs_cs = "{self}.f_entries.Remove({name}, out var r2cs_v) ? crt_R2csJson.s_Deserializer.m_OfValue(r2cs_v).m_Lenient({self}.f_lenient) : crt_R2csJson.s_Deserializer.m_Missing({name})"
    )]
    pub fn value(&mut self, name: Name) -> Deserializer {
        match self.entries.shift_remove(name.0) {
            Some(value) => Deserializer::of_value(value).lenient(self.lenient),
            None => Deserializer::missing(name),
        }
    }

    /// The value of the field, or the default without an entry (`#[serde(default)]`).
    pub fn value_or_default<'de, T: Deserialize<'de> + Default>(&mut self, name: Name) -> Result<T, Error> {
        if self.contains(Self::same(&name)) {
            T::deserialize(self.value(name))
        } else {
            Ok(T::default())
        }
    }

    /// The deserializer of the object of the entries that no field took (`#[serde(flatten)]`).
    #[cfg_attr(r2cs, r2cs_cs = "crt_R2csJson.s_Deserializer.m_OfValue({self}.f_entries)")]
    pub fn rest(&mut self) -> Deserializer {
        Deserializer::of_value(Value::Object(core::mem::take(&mut self.entries)))
    }

    /// An error for the first entry that no field took (`#[serde(deny_unknown_fields)]`).
    pub fn deny_unknown(&self) -> Result<(), Error> {
        if self.entries.len() == 0 {
            return Ok(());
        }
        Err(error_of_name(Name("unknown field"), Name::of_key(&self.entries, 0)))
    }
}

/// The variant of an enum that the transpiler reads for `#[derive(Deserialize)]` (see `Fields`).
pub struct Variant {
    name: Name,
    value: Value,
    /// only the name (a string)
    unit: bool,
}

impl Variant {
    pub fn name(&self) -> Name {
        Fields::same(&self.name)
    }

    /// The error of a name that is not of a variant.
    pub fn unknown(self) -> Error {
        error_of_name(Name("unknown variant"), self.name)
    }

    /// The value of a unit variant: none, or null.
    pub fn unit(self) -> Result<(), Error> {
        if Deserializer::of_value(self.value).is_null() { Ok(()) } else { Err(expected(Name("unit variant"))) }
    }

    /// The deserializer of the value of a newtype variant.
    pub fn value(self) -> Result<Deserializer, Error> {
        if self.unit { Err(expected(Name("newtype variant"))) } else { Ok(Deserializer::of_value(self.value)) }
    }
}

/// The elements of a tuple struct that the transpiler reads for `#[derive(Deserialize)]` (see
/// `Fields`).
pub struct Elements {
    items: Items,
    index: usize,
}

impl Elements {
    /// The deserializer of the next element (`elements` checked the number).
    pub fn next(&mut self) -> Deserializer {
        self.index += 1;
        Deserializer::of_value(self.items.at(self.index - 1))
    }
}

/// Parses the whole input as a JSON value.
pub fn parse(input: &[u8]) -> Result<Value, Error> {
    match core::str::from_utf8(input) {
        Ok(input) => parse_str(input),
        Err(_) => Err(expected(Name("UTF-8"))),
    }
}

#[cfg_attr(
    r2cs,
    r2cs_cs = "Anatawa12.SimpleJson.JsonParser.Parse({input})"
)]
fn parse_str(input: &str) -> Result<Value, Error> {
    serde_json::from_str(input)
}

/// serde_json's `from_slice`.
pub fn from_slice<'a, T>(v: &'a [u8]) -> Result<T, Error>
where
    T: Deserialize<'a>,
{
    T::deserialize(Deserializer::from_slice(v))
}

/// serde_json's `from_str`.
pub fn from_str<'a, T>(s: &'a str) -> Result<T, Error>
where
    T: Deserialize<'a>,
{
    T::deserialize(Deserializer::of_value(parse_str(s)?))
}

/// `io::Error::from` of a JSON error.
pub fn into_io_error(error: Error) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, error)
}

/// The methods of `serde_path_to_error::Error`, which is the original error with `--serde-json`
/// (`r2cs_fixed` in `r2cs-attrs-json.toml`): it has no path.
#[cfg_attr(r2cs, r2cs_inherent)]
pub trait ErrorWithPath: Sized {
    fn inner(&self) -> &Self;
    fn into_inner(self) -> Self;
}

impl ErrorWithPath for Error {
    fn inner(&self) -> &Error {
        self
    }

    fn into_inner(self) -> Error {
        self
    }
}

/// `T::deserialize` (for `serde_path_to_error::deserialize`).
pub fn deserialize<'de, T>(deserializer: Deserializer) -> Result<T, Error>
where
    T: Deserialize<'de>,
{
    T::deserialize(deserializer)
}

/// A value read into a deserializer of it, to read it again: serde-value's `Value` with
/// `--serde-json` (its `r2cs_fixed` in `r2cs-attrs-json.toml`), as the deserializer is the
/// parsed value already (vrc-get reads a manifest into a `Value` to skip it if it is broken).
impl<'de> Deserialize<'de> for Deserializer {
    #[cfg_attr(
        all(r2cs, r2cs_serde_json),
        r2cs_cs = "{deserializer}"
    )]
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(Self::of_value)
    }
}

/// The calls that the transpiler does not write as direct calls of the visitor (generic over it).
impl<'de> de::Deserializer<'de> for Deserializer {
    type Error = Error;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        if self.is_null() {
            visitor.visit_unit()
        } else if self.is_bool() {
            visitor.visit_bool(self.take_bool())
        } else if self.is_u64() {
            visitor.visit_u64(self.take_u64())
        } else if self.is_i64() {
            visitor.visit_i64(self.take_i64())
        } else if self.is_f64() {
            visitor.visit_f64(self.take_f64())
        } else if self.is_string() {
            visitor.visit_string(self.take_string())
        } else if self.is_seq() {
            visitor.visit_seq(self.take_seq())
        } else if self.is_map() {
            visitor.visit_map(self.take_map())
        } else {
            Err(self.invalid(Name("a value")))
        }
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        if self.missing || self.is_null() { visitor.visit_none() } else { visitor.visit_some(self) }
    }

    fn deserialize_enum<V>(self, _name: &'static str, _variants: &'static [&'static str], visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        visitor.visit_enum(self.variant()?)
    }

    fn deserialize_newtype_struct<V>(self, _name: &'static str, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_ignored_any<V>(self, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        visitor.visit_unit()
    }

    fn deserialize_str<V>(self, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        if self.is_string() { visitor.visit_borrowed_str(self.take_str()) } else { self.deserialize_any(visitor) }
    }

    serde_core::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char string
        bytes byte_buf unit unit_struct seq tuple
        tuple_struct map struct identifier
    }
}

/// The items of an array.
pub struct SeqAccess {
    items: Items,
    index: usize,
}

impl<'de> de::SeqAccess<'de> for SeqAccess {
    type Error = Error;

    fn next_element_seed<T>(&mut self, seed: T) -> Result<Option<T::Value>, Error>
    where
        T: DeserializeSeed<'de>,
    {
        if self.index >= self.items.len() {
            return Ok(None);
        }
        self.index += 1;
        seed.deserialize(Deserializer::of_value(self.items.at(self.index - 1))).map(Some)
    }

    // without the seed: serde's default method gives `PhantomData`, whose `DeserializeSeed` is
    // generic over `Deserialize`
    fn next_element<T>(&mut self) -> Result<Option<T>, Error>
    where
        T: Deserialize<'de>,
    {
        if self.index >= self.items.len() {
            return Ok(None);
        }
        self.index += 1;
        T::deserialize(Deserializer::of_value(self.items.at(self.index - 1))).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.items.len() - self.index)
    }
}

/// The entries of an object.
pub struct MapAccess {
    entries: Object,
    /// that of the next key: the value is that of the key before it
    index: usize,
}

impl MapAccess {
    fn has_key(&self) -> bool {
        self.index < self.entries.len()
    }

    /// The deserializer of the next key.
    fn key(&mut self) -> Deserializer {
        self.index += 1;
        Deserializer::of_value(Name::of_key(&self.entries, self.index - 1).into_value())
    }

    /// The deserializer of the value of the key.
    fn value(&mut self) -> Deserializer {
        Deserializer::of_value(value_at(&self.entries, self.index - 1))
    }
}

impl<'de> de::MapAccess<'de> for MapAccess {
    type Error = Error;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, Error>
    where
        K: DeserializeSeed<'de>,
    {
        if self.has_key() { seed.deserialize(self.key()).map(Some) } else { Ok(None) }
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, Error>
    where
        V: DeserializeSeed<'de>,
    {
        seed.deserialize(self.value())
    }

    // without the seed

    fn next_key<K>(&mut self) -> Result<Option<K>, Error>
    where
        K: Deserialize<'de>,
    {
        if self.has_key() { K::deserialize(self.key()).map(Some) } else { Ok(None) }
    }

    fn next_value<V>(&mut self) -> Result<V, Error>
    where
        V: Deserialize<'de>,
    {
        V::deserialize(self.value())
    }

    fn next_entry<K, V>(&mut self) -> Result<Option<(K, V)>, Error>
    where
        K: Deserialize<'de>,
        V: Deserialize<'de>,
    {
        if !self.has_key() {
            return Ok(None);
        }
        Ok(Some((K::deserialize(self.key())?, V::deserialize(self.value())?)))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.entries.len() - self.index)
    }
}

impl<'de> de::EnumAccess<'de> for Variant {
    type Error = Error;
    type Variant = Variant;

    fn variant_seed<V>(self, seed: V) -> Result<(V::Value, Variant), Error>
    where
        V: DeserializeSeed<'de>,
    {
        Ok((seed.deserialize(Deserializer::of_value(self.name().into_value()))?, self))
    }

    fn variant<V>(self) -> Result<(V, Variant), Error>
    where
        V: Deserialize<'de>,
    {
        Ok((V::deserialize(Deserializer::of_value(self.name().into_value()))?, self))
    }
}

impl<'de> de::VariantAccess<'de> for Variant {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        self.unit()
    }

    fn newtype_variant_seed<T>(self, seed: T) -> Result<T::Value, Error>
    where
        T: DeserializeSeed<'de>,
    {
        seed.deserialize(self.value()?)
    }

    fn newtype_variant<T>(self) -> Result<T, Error>
    where
        T: Deserialize<'de>,
    {
        T::deserialize(self.value()?)
    }

    fn tuple_variant<V>(self, _len: usize, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        de::Deserializer::deserialize_any(self.value()?, visitor)
    }

    fn struct_variant<V>(self, _fields: &'static [&'static str], visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        de::Deserializer::deserialize_any(self.value()?, visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads() {
        let input = r#"{"a": [1, -2, 3.5, "x", null, true], "b": {"c": "d"}}"#;
        let value: Value = serde_json::from_str(input).unwrap();
        assert_eq!(from_str::<Value>(input).unwrap(), value);
        assert_eq!(from_str::<Object>(input).unwrap(), *value.as_object().unwrap());
        assert_eq!(Deserializer::from_slice(b"[1]").read_map().unwrap_err().to_string(), "expected a map");
        assert!(from_str::<Value>("[1,]").is_err());
        assert!(from_slice::<Value>(b"\"\xff\"").is_err());
        assert_eq!(from_str::<i64>("-3").unwrap(), -3);
        assert_eq!(from_str::<u8>("300").unwrap_err().to_string(), "invalid value: integer `300`, expected u8");
        assert_eq!(from_str::<Option<u8>>("null").unwrap(), None);
        assert_eq!(from_str::<Vec<Option<u8>>>("[1, null]").unwrap(), [Some(1), None]);
        let map: std::collections::BTreeMap<String, String> = from_str(r#"{"a": "b", "c": "d"}"#).unwrap();
        assert_eq!(map["c"], "d");
    }

    #[test]
    fn fields() {
        let value = serde_json::json!({"a": 1, "b": 2, "d": null, "e": 5});
        let mut fields = Deserializer::of_value(value).fields().unwrap();
        fields.alias(Name("x"), Name("a"));
        assert!(fields.contains(Name("x")) && !fields.contains(Name("a")));
        assert_eq!(u8::deserialize(fields.value(Name("x"))).unwrap(), 1);
        assert_eq!(Option::<u8>::deserialize(fields.value(Name("d"))).unwrap(), None);
        assert_eq!(Option::<u8>::deserialize(fields.value(Name("c"))).unwrap(), None);
        assert_eq!(u8::deserialize(fields.value(Name("c"))).unwrap_err().to_string(), "missing field `c`");
        assert_eq!(fields.deny_unknown().unwrap_err().to_string(), "unknown field `b`");
        assert_eq!(Value::deserialize(fields.rest()).unwrap(), serde_json::json!({"b": 2, "e": 5}));
        assert!(fields.deny_unknown().is_ok());
        assert!(Deserializer::of_value(Value::Null).fields().is_err());
    }

    #[test]
    fn variants() {
        let unit = Deserializer::of_value("a".into()).variant().unwrap();
        assert_eq!(unit.name().0, "a");
        assert!(unit.unit().is_ok());
        let newtype = Deserializer::of_value(serde_json::json!({"b": 1})).variant().unwrap();
        assert_eq!(newtype.name().0, "b");
        assert_eq!(u8::deserialize(newtype.value().unwrap()).unwrap(), 1);
        assert!(Deserializer::of_value(serde_json::json!({"b": 1, "c": 2})).variant().is_err());
        assert!(Deserializer::of_value(serde_json::json!([])).variant().is_err());
    }
}
