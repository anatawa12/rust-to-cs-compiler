//! The JSON reader that the transpiled serde reads with when the transpiler fixes serde's input
//! traits (`Deserializer`, `MapAccess`, `de::Error`, ...) to the types of this crate (`--serde-json`
//! of the transpiler; see CLAUDE.md). In C#, the `Deserialize` impls then call these types without
//! witnesses, and serde_json's own deserializers (of a slice and of a `Value`) are not transpiled.
//!
//! The input is parsed into a [`Node`] first, which keeps the duplicate keys of an object: a
//! derived struct fails with a duplicate field as with serde_json, and [`Deserializer::dedup`]
//! (vrc-get's `DedupForwarder`) skips the later ones.
//!
//! The other deserializers that vrc-get passes to a `Deserialize` impl (a `&Value`,
//! `serde_value::Value`, ...) are converted to a [`Deserializer`] by the transpiler (the
//! `r2cs_to_fixed` attribute of `r2cs-attrs-json.toml`).
//!
//! TODO: the errors have no path (of `serde_path_to_error`) and no line and column of the value.
#![cfg_attr(r2cs, r2cs_name_override = "crt_R2csJson")]

use serde_core::de::{self, Deserialize, DeserializeSeed, Error as _, Unexpected, Visitor};
pub use serde_json::Error;

pub mod ser;

/// A JSON value. The entries of an object keep their order and the duplicate keys.
pub enum Node {
    Null,
    Bool(bool),
    U64(u64),
    I64(i64),
    F64(f64),
    String(String),
    Array(Vec<Node>),
    Object(Vec<(String, Node)>),
}

impl Node {
    fn unexpected(&self) -> Unexpected<'_> {
        match self {
            Node::Null => Unexpected::Unit,
            Node::Bool(b) => Unexpected::Bool(*b),
            Node::U64(n) => Unexpected::Unsigned(*n),
            Node::I64(n) => Unexpected::Signed(*n),
            Node::F64(n) => Unexpected::Float(*n),
            Node::String(s) => Unexpected::Str(s),
            Node::Array(_) => Unexpected::Seq,
            Node::Object(_) => Unexpected::Map,
        }
    }

    /// The node of a serde_json value.
    /// The node of serde's buffered value (see `Deserializer::of_flat`).
    #[cfg(r2cs_serde_json)]
    fn of_content(content: serde::__private230::de::Content) -> Node {
        use serde::__private230::de::Content;
        match content {
            Content::Bool(b) => Node::Bool(b),
            Content::U8(n) => Node::U64(n as u64),
            Content::U16(n) => Node::U64(n as u64),
            Content::U32(n) => Node::U64(n as u64),
            Content::U64(n) => Node::U64(n),
            Content::I8(n) => Node::I64(n as i64),
            Content::I16(n) => Node::I64(n as i64),
            Content::I32(n) => Node::I64(n as i64),
            Content::I64(n) => Node::I64(n),
            Content::F32(n) => Node::F64(n as f64),
            Content::F64(n) => Node::F64(n),
            Content::Char(c) => Node::String(c.to_string()),
            Content::String(s) => Node::String(s),
            Content::Str(s) => Node::String(s.to_string()),
            Content::ByteBuf(b) => Node::Array(b.into_iter().map(|b| Node::U64(b as u64)).collect()),
            Content::Bytes(b) => Node::Array(b.iter().map(|b| Node::U64(*b as u64)).collect()),
            Content::None | Content::Unit => Node::Null,
            Content::Some(c) | Content::Newtype(c) => Node::of_content(*c),
            Content::Seq(items) => Node::Array(items.into_iter().map(Node::of_content).collect()),
            Content::Map(entries) => Node::Object(
                (entries.into_iter())
                    .filter_map(|(k, v)| match Node::of_content(k) {
                        Node::String(k) => Some((k, Node::of_content(v))),
                        _ => None,
                    })
                    .collect(),
            ),
        }
    }

    pub fn of_value(value: &serde_json::Value) -> Node {
        match value {
            serde_json::Value::Null => Node::Null,
            serde_json::Value::Bool(b) => Node::Bool(*b),
            serde_json::Value::Number(n) => {
                if let Some(n) = n.as_u64() {
                    Node::U64(n)
                } else if let Some(n) = n.as_i64() {
                    Node::I64(n)
                } else {
                    Node::F64(n.as_f64().unwrap_or(0.0))
                }
            }
            serde_json::Value::String(s) => Node::String(s.clone()),
            serde_json::Value::Array(items) => Node::Array(items.iter().map(Node::of_value).collect()),
            serde_json::Value::Object(map) => Node::of_map(map),
        }
    }

    /// The node of a serde_json object.
    pub fn of_map(map: &serde_json::Map<String, serde_json::Value>) -> Node {
        Node::Object(map.iter().map(|(k, v)| (k.clone(), Node::of_value(v))).collect())
    }

    /// The node of a serde-value value, whose keys are strings (as it is read from JSON). Not
    /// with `--serde-json`, where serde-value's `Value` is this deserializer (below).
    #[cfg_attr(all(r2cs, r2cs_serde_json), r2cs_skip)]
    pub fn of_serde_value(value: serde_value::Value) -> Node {
        use serde_value::Value;
        match value {
            Value::Unit | Value::Option(None) => Node::Null,
            Value::Option(Some(v)) | Value::Newtype(v) => Node::of_serde_value(*v),
            Value::Bool(b) => Node::Bool(b),
            Value::U8(n) => Node::U64(n as u64),
            Value::U16(n) => Node::U64(n as u64),
            Value::U32(n) => Node::U64(n as u64),
            Value::U64(n) => Node::U64(n),
            Value::I8(n) => Node::I64(n as i64),
            Value::I16(n) => Node::I64(n as i64),
            Value::I32(n) => Node::I64(n as i64),
            Value::I64(n) => Node::I64(n),
            Value::F32(n) => Node::F64(n as f64),
            Value::F64(n) => Node::F64(n),
            Value::Char(c) => Node::String(c.to_string()),
            Value::String(s) => Node::String(s),
            Value::Bytes(b) => Node::Array(b.into_iter().map(|b| Node::U64(b as u64)).collect()),
            Value::Seq(items) => Node::Array(items.into_iter().map(Node::of_serde_value).collect()),
            Value::Map(map) => Node::Object(
                (map.into_iter())
                    .map(|(k, v)| {
                        let key = match k {
                            Value::String(s) => s,
                            _ => String::new(),
                        };
                        (key, Node::of_serde_value(v))
                    })
                    .collect(),
            ),
        }
    }
}

enum Kind {
    Node(Node),
    /// a key of an object, or the name of a variant
    Key(String),
    /// a missing field (serde's `MissingFieldDeserializer`): `None` for an `Option`
    Missing(&'static str),
    /// the input failed to parse
    Failed(Error),
}

/// The deserializer of a JSON value.
pub struct Deserializer {
    kind: Kind,
    /// whether the later duplicate keys of the objects are skipped (vrc-get's `DedupForwarder`)
    dedup: bool,
}

impl Deserializer {
    fn new(kind: Kind, dedup: bool) -> Self {
        Self { kind, dedup }
    }

    /// The deserializer of the node.
    pub fn of_node(node: Node) -> Self {
        Self::new(Kind::Node(node), false)
    }

    /// The deserializer of a serde_json value.
    pub fn of_value(value: &serde_json::Value) -> Self {
        Self::of_node(Node::of_value(value))
    }

    /// The deserializer of a serde_json object.
    pub fn of_map(map: &serde_json::Map<String, serde_json::Value>) -> Self {
        Self::of_node(Node::of_map(map))
    }

    /// The deserializer of a serde-value value.
    #[cfg_attr(all(r2cs, r2cs_serde_json), r2cs_skip)]
    pub fn of_serde_value(value: serde_value::Value) -> Self {
        Self::of_node(Node::of_serde_value(value))
    }

    /// The deserializer of the JSON value at the start of the input (the rest is not read, as
    /// serde_json's deserializer of a slice without its `end`).
    pub fn of_slice(input: &[u8]) -> Self {
        let mut parser = Parser { input, pos: 0 };
        let kind = match parser.parse_value() {
            Ok(node) => Kind::Node(node),
            Err(e) => Kind::Failed(e),
        };
        Self::new(kind, false)
    }

    /// The deserializer of a missing field (serde's `MissingFieldDeserializer`).
    pub fn missing(field: &'static str) -> Self {
        Self::new(Kind::Missing(field), false)
    }

    /// The same deserializer that skips the later duplicate keys of the objects, at any depth
    /// (vrc-get's `DedupForwarder`).
    pub fn dedup(self) -> Self {
        Self { kind: self.kind, dedup: true }
    }

    /// The deserializer of the flattened fields of a struct (serde's `FlatMapDeserializer`): an
    /// object of the entries that the other fields did not take, which it takes.
    // Only for the transpiler (`--serde-json`): it names serde's private `Content`, whose module
    // has the version of serde (`__private230`): update it with serde.
    #[cfg(r2cs_serde_json)]
    pub fn of_flat(entries: &mut Vec<Option<(serde::__private230::de::Content, serde::__private230::de::Content)>>) -> Self {
        let mut object = Vec::new();
        for entry in entries.iter_mut() {
            if let Some((key, value)) = entry.take() {
                if let Node::String(key) = Node::of_content(key) {
                    object.push((key, Node::of_content(value)));
                }
            }
        }
        Self::of_node(Node::Object(object))
    }

    fn child(&self, node: Node) -> Self {
        Self::new(Kind::Node(node), self.dedup)
    }
}

/// The kinds of the value and the values of them, for the calls of `deserialize_*` that the
/// transpiler writes as direct calls of the methods of the visitor (`src/codegen/serde_visit.rs`).
impl Deserializer {
    pub fn is_null(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::Null))
    }

    pub fn is_bool(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::Bool(_)))
    }

    pub fn is_u64(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::U64(_)))
    }

    pub fn is_i64(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::I64(_)))
    }

    pub fn is_f64(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::F64(_)))
    }

    pub fn is_string(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::String(_)) | Kind::Key(_))
    }

    pub fn is_seq(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::Array(_)))
    }

    pub fn is_map(&self) -> bool {
        matches!(self.kind, Kind::Node(Node::Object(_)))
    }

    // the values, after the tests above

    pub fn take_bool(self) -> bool {
        match self.kind {
            Kind::Node(Node::Bool(b)) => b,
            _ => unreachable!(),
        }
    }

    pub fn take_u64(self) -> u64 {
        match self.kind {
            Kind::Node(Node::U64(n)) => n,
            _ => unreachable!(),
        }
    }

    pub fn take_i64(self) -> i64 {
        match self.kind {
            Kind::Node(Node::I64(n)) => n,
            _ => unreachable!(),
        }
    }

    pub fn take_f64(self) -> f64 {
        match self.kind {
            Kind::Node(Node::F64(n)) => n,
            _ => unreachable!(),
        }
    }

    pub fn take_string(self) -> String {
        match self.kind {
            Kind::Node(Node::String(s)) | Kind::Key(s) => s,
            _ => unreachable!(),
        }
    }

    pub fn take_str(self) -> &'static str {
        leak(self.take_string())
    }

    pub fn take_seq(self) -> SeqAccess {
        match self.kind {
            Kind::Node(Node::Array(items)) => SeqAccess { items, index: 0, dedup: self.dedup },
            _ => unreachable!(),
        }
    }

    pub fn take_map(self) -> MapAccess {
        match self.kind {
            Kind::Node(Node::Object(entries)) => MapAccess::new(entries, self.dedup),
            _ => unreachable!(),
        }
    }

    /// The error for a value that the reader does not take: of another type than `expected`, or
    /// that of the input.
    pub fn invalid(self, expected: &dyn de::Expected) -> Error {
        match self.kind {
            Kind::Node(node) => Error::invalid_type(node.unexpected(), expected),
            Kind::Key(key) => Error::invalid_type(Unexpected::Str(&key), expected),
            Kind::Missing(field) => Error::missing_field(field),
            Kind::Failed(e) => e,
        }
    }
}

/// `deserialize` of the types of std, in place of their visitors (`r2cs-attrs-json.toml`).
impl Deserializer {
    pub fn read_bool(self) -> Result<bool, Error> {
        if self.is_bool() { Ok(self.take_bool()) } else { Err(self.invalid(&"a boolean")) }
    }

    pub fn read_string(self) -> Result<String, Error> {
        if self.is_string() { Ok(self.take_string()) } else { Err(self.invalid(&"a string")) }
    }

    pub fn read_str(self) -> Result<&'static str, Error> {
        if self.is_string() { Ok(self.take_str()) } else { Err(self.invalid(&"a string")) }
    }

    pub fn read_option<'de, T: Deserialize<'de>>(self) -> Result<Option<T>, Error> {
        match self.kind {
            Kind::Node(Node::Null) | Kind::Missing(_) => Ok(None),
            Kind::Failed(e) => Err(e),
            _ => Ok(Some(T::deserialize(self)?)),
        }
    }

    pub fn read_vec<'de, T: Deserialize<'de>>(self) -> Result<Vec<T>, Error> {
        if !self.is_seq() {
            return Err(self.invalid(&"a sequence"));
        }
        let dedup = self.dedup;
        let mut values = Vec::new();
        for node in self.take_seq().items {
            values.push(T::deserialize(Self::new(Kind::Node(node), dedup))?);
        }
        Ok(values)
    }
}

/// The entries of an object that a struct is read from, by the `Deserialize` impls that the
/// transpiler writes for `#[derive(Deserialize)]` (`src/codegen/serde_derive_json.rs`) in place of
/// serde_derive's visitor: each field takes its entry by its names (`value`).
pub struct Fields {
    entries: Vec<(String, Option<Node>)>,
    dedup: bool,
}

struct ExpectedStruct(&'static str);

impl de::Expected for ExpectedStruct {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        formatter.write_str("struct ")?;
        formatter.write_str(self.0)
    }
}

impl Deserializer {
    /// The entries of the object of the struct of the name (an error for another value).
    pub fn fields(self, name: &'static str) -> Result<Fields, Error> {
        let dedup = self.dedup;
        match self.kind {
            Kind::Node(Node::Object(entries)) => {
                let mut kept: Vec<(String, Option<Node>)> = Vec::new();
                for (key, value) in entries {
                    // the later ones of a key are skipped (vrc-get's `DedupForwarder`)
                    if !(dedup && kept.iter().any(|(k, _)| *k == key)) {
                        kept.push((key, Some(value)));
                    }
                }
                Ok(Fields { entries: kept, dedup })
            }
            kind => Err(Self::new(kind, dedup).invalid(&ExpectedStruct(name))),
        }
    }
}

impl Deserializer {
    /// serde_json's `Value` of the input (`Value::deserialize`, without its visitor). Of the later
    /// duplicate keys of an object, the last one is kept as by serde_json, or the first one with
    /// vrc-get's `DedupForwarder`.
    pub fn into_json_value(self) -> Result<serde_json::Value, Error> {
        match self.kind {
            Kind::Node(node) => Ok(json_value(node, self.dedup)),
            Kind::Key(key) => Ok(serde_json::Value::String(key)),
            Kind::Missing(field) => Err(Error::missing_field(field)),
            Kind::Failed(e) => Err(e),
        }
    }

    /// serde_json's `Map` of the input (`Map::deserialize`, without its visitor).
    pub fn into_json_map(self) -> Result<serde_json::Map<String, serde_json::Value>, Error> {
        let dedup = self.dedup;
        match self.kind {
            Kind::Node(Node::Object(entries)) => Ok(json_map(entries, dedup)),
            kind => Err(Self::new(kind, dedup).invalid(&"a map")),
        }
    }
}

pub(crate) fn json_value(node: Node, dedup: bool) -> serde_json::Value {
    use serde_json::Value;
    match node {
        Node::Null => Value::Null,
        Node::Bool(b) => Value::Bool(b),
        Node::U64(n) => Value::from(n),
        Node::I64(n) => Value::from(n),
        Node::F64(f) => Value::from(f),
        Node::String(s) => Value::String(s),
        Node::Array(items) => Value::Array(items.into_iter().map(|item| json_value(item, dedup)).collect()),
        Node::Object(entries) => Value::Object(json_map(entries, dedup)),
    }
}

fn json_map(entries: Vec<(String, Node)>, dedup: bool) -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    for (key, value) in entries {
        if !(dedup && map.contains_key(&key)) {
            map.insert(key, json_value(value, dedup));
        }
    }
    map
}

/// The variant of an enum that the transpiler reads for `#[derive(Deserialize)]` (see `Fields`).
pub struct Variant {
    index: u32,
    value: Option<Node>,
    dedup: bool,
}

/// The elements of a tuple struct that the transpiler reads for `#[derive(Deserialize)]` (see
/// `Fields`), last first.
pub struct Elements {
    items: Vec<Node>,
    dedup: bool,
}

struct ExpectedTuple(&'static str, usize);

impl de::Expected for ExpectedTuple {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        formatter.write_str("tuple struct ")?;
        formatter.write_str(self.0)?;
        formatter.write_str(" with ")?;
        core::fmt::Display::fmt(&self.1, formatter)?;
        formatter.write_str(if self.1 == 1 { " element" } else { " elements" })
    }
}

impl Deserializer {
    /// The variant of an externally tagged enum: a string, or an object of one entry. `names` are
    /// the names of the variants with their aliases (also those of the error of an unknown one, as
    /// serde_derive's `VARIANTS`), `indexes` the index of the variant of each, and `other` the
    /// variant of the unknown ones (`#[serde(other)]`), `u32::MAX` for none.
    pub fn variant(self, names: &'static [&'static str], indexes: &'static [u32], other: u32) -> Result<Variant, Error> {
        let dedup = self.dedup;
        let (name, value) = match self.kind {
            Kind::Node(Node::String(name)) | Kind::Key(name) => (name, None),
            Kind::Node(Node::Object(mut entries)) if entries.len() == 1 => {
                let (name, value) = entries.pop().unwrap();
                (name, Some(value))
            }
            Kind::Node(Node::Object(_)) => return Err(Error::invalid_value(Unexpected::Map, &"map with a single key")),
            Kind::Node(node) => return Err(Error::invalid_type(node.unexpected(), &"string or map")),
            Kind::Missing(field) => return Err(Error::missing_field(field)),
            Kind::Failed(e) => return Err(e),
        };
        let index = match names.iter().position(|n| *n == name) {
            Some(position) => indexes[position],
            None if other != u32::MAX => other,
            None => return Err(Error::unknown_variant(&name, names)),
        };
        Ok(Variant { index, value, dedup })
    }

    /// The elements of the array of a tuple struct of the name and the number of fields.
    pub fn elements(self, name: &'static str, len: usize) -> Result<Elements, Error> {
        let dedup = self.dedup;
        match self.kind {
            Kind::Node(Node::Array(mut items)) => {
                if items.len() != len {
                    return Err(Error::invalid_length(items.len(), &ExpectedTuple(name, len)));
                }
                items.reverse();
                Ok(Elements { items, dedup })
            }
            kind => Err(Self::new(kind, dedup).invalid(&ExpectedTuple(name, len))),
        }
    }
}

impl Variant {
    /// The index of the variant in the enum.
    pub fn index(&self) -> u32 {
        self.index
    }

    /// The value of a unit variant: none, or null.
    pub fn unit(self) -> Result<(), Error> {
        de::VariantAccess::unit_variant(VariantAccess { value: self.value, dedup: self.dedup })
    }

    /// The deserializer of the value of a newtype variant.
    pub fn value(self) -> Result<Deserializer, Error> {
        VariantAccess { value: self.value, dedup: self.dedup }.deserializer("newtype variant")
    }
}

impl Elements {
    /// The deserializer of the next element (`elements` checked the number).
    pub fn next(&mut self) -> Deserializer {
        Deserializer::new(Kind::Node(self.items.pop().unwrap()), self.dedup)
    }
}

impl Fields {
    /// Whether the object has an entry of the field, with one of the names.
    pub fn contains(&self, names: &'static [&'static str]) -> bool {
        self.entries.iter().any(|(key, _)| names.contains(&key.as_str()))
    }

    /// The deserializer of the field, of the entry with one of the names (the first is the name of
    /// the field): a missing field (`None` of an `Option`, a `missing field` error of the others)
    /// without one, and a duplicate field error with more than one.
    pub fn value(&mut self, names: &'static [&'static str]) -> Deserializer {
        let mut found = None;
        for (key, value) in self.entries.iter_mut() {
            if names.contains(&key.as_str()) {
                if found.is_some() {
                    return Deserializer::new(Kind::Failed(Error::duplicate_field(names[0])), false);
                }
                found = Some(value.take());
            }
        }
        match found {
            Some(Some(node)) => Deserializer::new(Kind::Node(node), self.dedup),
            _ => Deserializer::missing(names[0]),
        }
    }

    /// The deserializer of the object of the entries that no field took (`#[serde(flatten)]`).
    pub fn rest(&mut self) -> Deserializer {
        let entries = (self.entries.iter_mut())
            .filter_map(|(key, value)| Some((key.clone(), value.take()?)))
            .collect();
        Deserializer::new(Kind::Node(Node::Object(entries)), self.dedup)
    }

    /// An error for the first entry that is not of the fields (`#[serde(deny_unknown_fields)]`).
    pub fn deny_unknown(&self, fields: &'static [&'static str]) -> Result<(), Error> {
        for (key, _) in &self.entries {
            if !fields.contains(&key.as_str()) {
                return Err(Error::unknown_field(key, fields));
            }
        }
        Ok(())
    }
}

/// Parses the whole input as a JSON value.
pub fn parse(input: &[u8]) -> Result<Node, Error> {
    let mut parser = Parser { input, pos: 0 };
    let node = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.pos != input.len() {
        return Err(parser.error(Syntax::TrailingCharacters));
    }
    Ok(node)
}

/// serde_json's `from_slice`.
pub fn from_slice<'a, T>(v: &'a [u8]) -> Result<T, Error>
where
    T: Deserialize<'a>,
{
    T::deserialize(Deserializer::of_node(parse(v)?))
}

/// serde_json's `from_str`.
pub fn from_str<'a, T>(s: &'a str) -> Result<T, Error>
where
    T: Deserialize<'a>,
{
    from_slice(s.as_bytes())
}

/// serde's `__private::de::missing_field`: `None` for an `Option`, an error for the others.
pub fn missing_field<'de, V>(field: &'static str) -> Result<V, Error>
where
    V: Deserialize<'de>,
{
    V::deserialize(Deserializer::missing(field))
}

/// `T::deserialize` (for `serde_path_to_error::deserialize`).
pub fn deserialize<'de, T>(deserializer: Deserializer) -> Result<T, Error>
where
    T: Deserialize<'de>,
{
    T::deserialize(deserializer)
}

struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn error(&self, code: Syntax) -> Error {
        let mut line = 1;
        let mut column = 0;
        // the position after the character of the error, as serde_json's (`peek_error`)
        for &b in &self.input[..(self.pos + 1).min(self.input.len())] {
            if b == b'\n' {
                line += 1;
                column = 0;
            } else {
                column += 1;
            }
        }
        syntax_error(code, line, column)
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(b' ' | b'\n' | b'\t' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    fn eat(&mut self, literal: &[u8]) -> Result<(), Error> {
        for &expected in literal {
            match self.peek() {
                None => return Err(self.error(Syntax::EofWhileParsingValue)),
                Some(b) if b == expected => self.pos += 1,
                Some(_) => return Err(self.error(Syntax::ExpectedSomeIdent)),
            }
        }
        Ok(())
    }

    fn parse_value(&mut self) -> Result<Node, Error> {
        self.skip_whitespace();
        match self.peek() {
            None => Err(self.error(Syntax::EofWhileParsingValue)),
            Some(b'n') => self.eat(b"null").map(|_| Node::Null),
            Some(b't') => self.eat(b"true").map(|_| Node::Bool(true)),
            Some(b'f') => self.eat(b"false").map(|_| Node::Bool(false)),
            Some(b'"') => {
                self.pos += 1;
                self.parse_string().map(Node::String)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(b'[') => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_whitespace();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(Node::Array(items));
                }
                loop {
                    items.push(self.parse_value()?);
                    self.skip_whitespace();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(Node::Array(items));
                        }
                        None => return Err(self.error(Syntax::EofWhileParsingList)),
                        Some(_) => return Err(self.error(Syntax::ExpectedListCommaOrEnd)),
                    }
                }
            }
            Some(b'{') => {
                self.pos += 1;
                let mut entries = Vec::new();
                self.skip_whitespace();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(Node::Object(entries));
                }
                loop {
                    self.skip_whitespace();
                    match self.peek() {
                        Some(b'"') => self.pos += 1,
                        None => return Err(self.error(Syntax::EofWhileParsingObject)),
                        Some(_) => return Err(self.error(Syntax::KeyMustBeAString)),
                    }
                    let key = self.parse_string()?;
                    self.skip_whitespace();
                    match self.peek() {
                        Some(b':') => self.pos += 1,
                        None => return Err(self.error(Syntax::EofWhileParsingObject)),
                        Some(_) => return Err(self.error(Syntax::ExpectedColon)),
                    }
                    let value = self.parse_value()?;
                    entries.push((key, value));
                    self.skip_whitespace();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(Node::Object(entries));
                        }
                        None => return Err(self.error(Syntax::EofWhileParsingObject)),
                        Some(_) => return Err(self.error(Syntax::ExpectedObjectCommaOrEnd)),
                    }
                }
            }
            Some(_) => Err(self.error(Syntax::ExpectedSomeValue)),
        }
    }

    /// The string after its `"`.
    fn parse_string(&mut self) -> Result<String, Error> {
        let mut out = String::new();
        let mut start = self.pos;
        loop {
            let Some(b) = self.peek() else {
                return Err(self.error(Syntax::EofWhileParsingString));
            };
            match b {
                b'"' | b'\\' => {
                    self.push_utf8(&mut out, start)?;
                    self.pos += 1;
                    if b == b'"' {
                        return Ok(out);
                    }
                    self.parse_escape(&mut out)?;
                    start = self.pos;
                }
                0..0x20 => {
                    return Err(self.error(Syntax::ControlCharacterWhileParsingString));
                }
                _ => self.pos += 1,
            }
        }
    }

    fn push_utf8(&self, out: &mut String, start: usize) -> Result<(), Error> {
        match core::str::from_utf8(&self.input[start..self.pos]) {
            Ok(s) => {
                out.push_str(s);
                Ok(())
            }
            Err(_) => Err(self.error(Syntax::InvalidUnicodeCodePoint)),
        }
    }

    /// The escape after its `\`.
    fn parse_escape(&mut self, out: &mut String) -> Result<(), Error> {
        let Some(b) = self.peek() else {
            return Err(self.error(Syntax::EofWhileParsingString));
        };
        self.pos += 1;
        let c = match b {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let first = self.parse_hex4()?;
                let code = if (0xD800..0xDC00).contains(&first) {
                    if self.peek() != Some(b'\\') || self.input.get(self.pos + 1) != Some(&b'u') {
                        return Err(self.error(Syntax::LoneLeadingSurrogateInHexEscape));
                    }
                    self.pos += 2;
                    let second = self.parse_hex4()?;
                    if !(0xDC00..0xE000).contains(&second) {
                        return Err(self.error(Syntax::LoneLeadingSurrogateInHexEscape));
                    }
                    0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                } else {
                    first
                };
                match char::from_u32(code) {
                    Some(c) => c,
                    None => return Err(self.error(Syntax::InvalidUnicodeCodePoint)),
                }
            }
            _ => return Err(self.error(Syntax::InvalidEscape)),
        };
        out.push(c);
        Ok(())
    }

    fn parse_hex4(&mut self) -> Result<u32, Error> {
        let mut n = 0;
        for _ in 0..4 {
            let digit = match self.peek() {
                Some(b @ b'0'..=b'9') => b - b'0',
                Some(b @ b'a'..=b'f') => b - b'a' + 10,
                Some(b @ b'A'..=b'F') => b - b'A' + 10,
                None => return Err(self.error(Syntax::EofWhileParsingString)),
                Some(_) => return Err(self.error(Syntax::InvalidEscape)),
            };
            self.pos += 1;
            n = n * 16 + digit as u32;
        }
        Ok(n)
    }

    fn skip_digits(&mut self) -> usize {
        let start = self.pos;
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        self.pos - start
    }

    fn parse_number(&mut self) -> Result<Node, Error> {
        let start = self.pos;
        let negative = self.peek() == Some(b'-');
        if negative {
            self.pos += 1;
        }
        let int_start = self.pos;
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.skip_digits();
            }
            _ => return Err(self.error(Syntax::InvalidNumber)),
        }
        let int_end = self.pos;
        let mut float = false;
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if self.skip_digits() == 0 {
                return Err(self.error(Syntax::InvalidNumber));
            }
            float = true;
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.pos += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.pos += 1;
            }
            if self.skip_digits() == 0 {
                return Err(self.error(Syntax::InvalidNumber));
            }
            float = true;
        }
        if !float {
            let mut n: u64 = 0;
            let mut overflow = false;
            for &b in &self.input[int_start..int_end] {
                match n.checked_mul(10).and_then(|n| n.checked_add((b - b'0') as u64)) {
                    Some(m) => n = m,
                    None => overflow = true,
                }
            }
            if !overflow {
                if !negative {
                    return Ok(Node::U64(n));
                }
                // `-0` is a float, as serde_json's
                if n != 0 && n <= i64::MAX as u64 + 1 {
                    return Ok(Node::I64((n as i64).wrapping_neg()));
                }
            }
        }
        // the input is ASCII
        let text = core::str::from_utf8(&self.input[start..self.pos]).unwrap_or("0");
        Ok(Node::F64(parse_f64(text)))
    }
}

#[cfg_attr(r2cs, r2cs_cs = "double.Parse({text}.ToString(), global::System.Globalization.CultureInfo.InvariantCulture)")]
fn parse_f64(text: &str) -> f64 {
    text.parse().unwrap_or(0.0)
}

/// A value read into a deserializer of it, to read it again: serde-value's `Value` with
/// `--serde-json` (its `r2cs_fixed` in `r2cs-attrs-json.toml`), as the deserializer is the
/// parsed value already (vrc-get reads a manifest into a `Value` to skip it if it is broken).
impl<'de> Deserialize<'de> for Deserializer {
    #[cfg_attr(
        all(r2cs, r2cs_serde_json),
        r2cs_cs = "crt_Core.mod_Result.s_Result<crt_R2csJson.s_Deserializer, crt_SerdeJson.mod_Error.s_Error>.v_Ok.ctor({deserializer})"
    )]
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde_value::Value::deserialize(deserializer).map(Self::of_serde_value)
    }
}

impl<'de> de::Deserializer<'de> for Deserializer {
    type Error = Error;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        let dedup = self.dedup;
        match self.kind {
            Kind::Node(node) => match node {
                Node::Null => visitor.visit_unit(),
                Node::Bool(b) => visitor.visit_bool(b),
                Node::U64(n) => visitor.visit_u64(n),
                Node::I64(n) => visitor.visit_i64(n),
                Node::F64(n) => visitor.visit_f64(n),
                Node::String(s) => visitor.visit_string(s),
                Node::Array(items) => {
                    let len = items.len();
                    let mut seq = SeqAccess { items, index: 0, dedup };
                    let value = visitor.visit_seq(&mut seq)?;
                    if seq.index < len {
                        return Err(Error::invalid_length(len, &"fewer elements in array"));
                    }
                    Ok(value)
                }
                Node::Object(entries) => {
                    let mut map = MapAccess::new(entries, dedup);
                    let len = map.entries.len();
                    let value = visitor.visit_map(&mut map)?;
                    if map.index < len {
                        return Err(Error::invalid_length(len, &"fewer elements in map"));
                    }
                    Ok(value)
                }
            },
            Kind::Key(key) => visitor.visit_string(key),
            Kind::Missing(field) => Err(Error::missing_field(field)),
            Kind::Failed(e) => Err(e),
        }
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        match self.kind {
            Kind::Node(Node::Null) | Kind::Missing(_) => visitor.visit_none(),
            Kind::Failed(e) => Err(e),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_enum<V>(self, _name: &'static str, _variants: &'static [&'static str], visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        let dedup = self.dedup;
        match self.kind {
            Kind::Node(Node::String(variant)) | Kind::Key(variant) => {
                visitor.visit_enum(EnumAccess { variant, value: None, dedup })
            }
            Kind::Node(Node::Object(mut entries)) if entries.len() == 1 => {
                let (variant, value) = entries.pop().unwrap();
                visitor.visit_enum(EnumAccess { variant, value: Some(value), dedup })
            }
            Kind::Node(Node::Object(_)) => {
                Err(Error::invalid_value(Unexpected::Map, &"map with a single key"))
            }
            Kind::Node(node) => Err(Error::invalid_type(node.unexpected(), &"string or map")),
            Kind::Missing(field) => Err(Error::missing_field(field)),
            Kind::Failed(e) => Err(e),
        }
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
        match self.kind {
            Kind::Failed(e) => Err(e),
            _ => visitor.visit_unit(),
        }
    }

    /// A string as borrowed (`visit_borrowed_str`), for `&'de str` (vrc-get reads keys so). The
    /// nodes are owned: the string is leaked, which is nothing in C# (garbage collected), and only
    /// the tests run it in Rust.
    fn deserialize_str<V>(self, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        match self.kind {
            Kind::Node(Node::String(s)) | Kind::Key(s) => visitor.visit_borrowed_str(leak(s)),
            kind => Self::new(kind, self.dedup).deserialize_any(visitor),
        }
    }

    serde_core::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char string
        bytes byte_buf unit unit_struct seq tuple
        tuple_struct map struct identifier
    }
}

/// The items of an array.
pub struct SeqAccess {
    items: Vec<Node>,
    index: usize,
    dedup: bool,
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
        let node = core::mem::replace(&mut self.items[self.index], Node::Null);
        self.index += 1;
        seed.deserialize(Deserializer::new(Kind::Node(node), self.dedup)).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.items.len() - self.index)
    }
}

/// The entries of an object.
pub struct MapAccess {
    entries: Vec<(String, Node)>,
    index: usize,
    value: Option<Node>,
    dedup: bool,
}

impl MapAccess {
    fn new(mut entries: Vec<(String, Node)>, dedup: bool) -> Self {
        if dedup {
            let mut kept: Vec<(String, Node)> = Vec::new();
            for (key, value) in entries {
                if !kept.iter().any(|(k, _)| *k == key) {
                    kept.push((key, value));
                }
            }
            entries = kept;
        }
        MapAccess { entries, index: 0, value: None, dedup }
    }

    /// The deserializer of the next key.
    fn key(&mut self) -> Option<Deserializer> {
        if self.index >= self.entries.len() {
            return None;
        }
        let (key, value) = core::mem::replace(&mut self.entries[self.index], (String::new(), Node::Null));
        self.index += 1;
        self.value = Some(value);
        Some(Deserializer::new(Kind::Key(key), self.dedup))
    }

    /// The deserializer of the value of the key.
    fn value(&mut self) -> Deserializer {
        let kind = match self.value.take() {
            Some(node) => Kind::Node(node),
            None => Kind::Failed(Error::custom("value is missing")),
        };
        Deserializer::new(kind, self.dedup)
    }
}

impl<'de> de::MapAccess<'de> for MapAccess {
    type Error = Error;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, Error>
    where
        K: DeserializeSeed<'de>,
    {
        match self.key() {
            Some(key) => Ok(Some(seed.deserialize(key)?)),
            None => Ok(None),
        }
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
        match self.key() {
            Some(key) => Ok(Some(K::deserialize(key)?)),
            None => Ok(None),
        }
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
        match self.key() {
            Some(key) => Ok(Some((K::deserialize(key)?, V::deserialize(self.value())?))),
            None => Ok(None),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.entries.len() - self.index)
    }
}

/// The variant of an enum: a string, or an object with a single key.
pub struct EnumAccess {
    variant: String,
    value: Option<Node>,
    dedup: bool,
}

impl<'de> de::EnumAccess<'de> for EnumAccess {
    type Error = Error;
    type Variant = VariantAccess;

    fn variant_seed<V>(self, seed: V) -> Result<(V::Value, VariantAccess), Error>
    where
        V: DeserializeSeed<'de>,
    {
        let variant = seed.deserialize(Deserializer::new(Kind::Key(self.variant), self.dedup))?;
        Ok((variant, VariantAccess { value: self.value, dedup: self.dedup }))
    }
}

/// The value of a variant of an enum.
pub struct VariantAccess {
    value: Option<Node>,
    dedup: bool,
}

impl VariantAccess {
    fn deserializer(self, expected: &'static str) -> Result<Deserializer, Error> {
        match self.value {
            Some(node) => Ok(Deserializer::new(Kind::Node(node), self.dedup)),
            None => Err(Error::invalid_type(Unexpected::UnitVariant, &expected)),
        }
    }
}

impl<'de> de::VariantAccess<'de> for VariantAccess {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        match self.value {
            None | Some(Node::Null) => Ok(()),
            Some(node) => Err(Error::invalid_type(node.unexpected(), &"unit variant")),
        }
    }

    fn newtype_variant_seed<T>(self, seed: T) -> Result<T::Value, Error>
    where
        T: DeserializeSeed<'de>,
    {
        seed.deserialize(self.deserializer("newtype variant")?)
    }

    fn tuple_variant<V>(self, _len: usize, visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        de::Deserializer::deserialize_any(self.deserializer("tuple variant")?, visitor)
    }

    fn struct_variant<V>(self, _fields: &'static [&'static str], visitor: V) -> Result<V::Value, Error>
    where
        V: Visitor<'de>,
    {
        de::Deserializer::deserialize_any(self.deserializer("struct variant")?, visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_value_as_serde_json() {
        let input = br#"{"a": [1, -2, 3.5, "x", null, true], "b": {}, "a": 3}"#;
        let of = |dedup: bool| {
            let d = Deserializer::of_node(parse(input).unwrap());
            if dedup { d.dedup() } else { d }
        };
        let serde_json: serde_json::Value = serde_json::from_slice(input).unwrap();
        assert_eq!(of(false).into_json_value().unwrap(), serde_json);
        assert_eq!(of(false).into_json_map().unwrap(), *serde_json.as_object().unwrap());
        assert_eq!(of(true).into_json_value().unwrap(), serde_json::json!({"a": [1, -2, 3.5, "x", null, true], "b": {}}));
        assert!(Deserializer::of_node(parse(b"[1]").unwrap()).into_json_map().is_err());
    }

    #[test]
    fn parses() {
        let value: serde_json::Value =
            from_str(r#"{"a": [1, -2, 3.5, "x\u00e9\ud83d\ude00", null, true], "b": {}}"#).unwrap();
        assert_eq!(value, serde_json::json!({"a": [1, -2, 3.5, "xé😀", null, true], "b": {}}));
        assert!(from_str::<serde_json::Value>("[1,]").is_err());
        assert!(from_str::<serde_json::Value>("{} x").is_err());
        assert_eq!(from_str::<u64>("18446744073709551615").unwrap(), u64::MAX);
        assert_eq!(from_str::<i64>("-9223372036854775808").unwrap(), i64::MIN);
        assert_eq!(from_str::<f64>("1e400").unwrap(), f64::INFINITY);
        assert_eq!(from_str::<Option<u8>>("null").unwrap(), None);
    }

    #[test]
    fn dedup() {
        let node = parse(br#"{"a": 1, "a": 2, "b": {"c": 3, "c": 4}}"#).unwrap();
        let value = serde_json::Value::deserialize(Deserializer::of_node(node).dedup()).unwrap();
        assert_eq!(value, serde_json::json!({"a": 1, "b": {"c": 3}}));
    }
}

/// The string as `&'static str` (see `Deserializer::deserialize_str`).
#[cfg_attr(r2cs, r2cs_cs = "{s}.m_AsStr()")]
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The syntax errors of the parser: serde_json's `ErrorCode`, whose category (`classify`, which
/// vrc-get reads) is of the code.
#[derive(Clone, Copy)]
enum Syntax {
    EofWhileParsingList,
    EofWhileParsingObject,
    EofWhileParsingString,
    EofWhileParsingValue,
    ExpectedColon,
    ExpectedListCommaOrEnd,
    ExpectedObjectCommaOrEnd,
    ExpectedSomeIdent,
    ExpectedSomeValue,
    InvalidEscape,
    InvalidNumber,
    InvalidUnicodeCodePoint,
    ControlCharacterWhileParsingString,
    KeyMustBeAString,
    LoneLeadingSurrogateInHexEscape,
    TrailingCharacters,
}

impl Syntax {
    fn message(self) -> &'static str {
        match self {
            Syntax::EofWhileParsingList => "EOF while parsing a list",
            Syntax::EofWhileParsingObject => "EOF while parsing an object",
            Syntax::EofWhileParsingString => "EOF while parsing a string",
            Syntax::EofWhileParsingValue => "EOF while parsing a value",
            Syntax::ExpectedColon => "expected `:`",
            Syntax::ExpectedListCommaOrEnd => "expected `,` or `]`",
            Syntax::ExpectedObjectCommaOrEnd => "expected `,` or `}`",
            Syntax::ExpectedSomeIdent => "expected ident",
            Syntax::ExpectedSomeValue => "expected value",
            Syntax::InvalidEscape => "invalid escape",
            Syntax::InvalidNumber => "invalid number",
            Syntax::InvalidUnicodeCodePoint => "invalid unicode code point",
            Syntax::ControlCharacterWhileParsingString => "control character (\\u0000-\\u001F) found while parsing a string",
            Syntax::KeyMustBeAString => "key must be a string",
            Syntax::LoneLeadingSurrogateInHexEscape => "lone leading surrogate in hex escape",
            Syntax::TrailingCharacters => "trailing characters",
        }
    }
}

/// serde_json's syntax error (in Rust, a custom error of the same message, whose category is
/// data). In C#, the code of an EOF is its own (its category is `Eof`) and the others are the
/// message, as `Display` and `classify` of `ErrorCode` know only these (`r2cs-attrs-json.toml`).
#[cfg_attr(r2cs, r2cs_cs = "crt_SerdeJson.mod_Error.s_Error.m_Syntax({code} switch {{ crt_R2csJson.s_Syntax.v_EofWhileParsingList => crt_SerdeJson.mod_Error.s_ErrorCode.v_EofWhileParsingList.instance, crt_R2csJson.s_Syntax.v_EofWhileParsingObject => crt_SerdeJson.mod_Error.s_ErrorCode.v_EofWhileParsingObject.instance, crt_R2csJson.s_Syntax.v_EofWhileParsingString => crt_SerdeJson.mod_Error.s_ErrorCode.v_EofWhileParsingString.instance, crt_R2csJson.s_Syntax.v_EofWhileParsingValue => crt_SerdeJson.mod_Error.s_ErrorCode.v_EofWhileParsingValue.instance, _ => crt_SerdeJson.mod_Error.s_ErrorCode.v_Message.ctor({code}.m_Message()) }}, {line}, {column})")]
fn syntax_error(code: Syntax, line: usize, column: usize) -> Error {
    Error::custom(format!("{} at line {line} column {column}", code.message()))
}
