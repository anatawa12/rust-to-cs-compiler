//! The JSON writer that the transpiled serde writes with when the transpiler fixes serde's output
//! traits (`Serializer`, `SerializeSeq`, `ser::Error`, ...) to the types of this module
//! (`--serde-json`; see CLAUDE.md). A value is serialized to a [`Node`], which is then written as
//! JSON in the form of serde_json (compact, or pretty with an indent of two spaces).
//!
//! serde_json's own serializers (of a writer and of a `Value`) are not transpiled: the functions
//! that use them (`serde_json::to_string`, ..., vrc-get's `to_vec_pretty_os_eol`) are replaced by
//! those of this module (`r2cs_cs` of `r2cs-attrs-json.toml`).

use crate::Node;
use serde_core::ser::{self, Error as _, Serialize};
pub use serde_json::Error;

/// The entries that a flattened value (`#[serde(flatten)]`) is serialized into.
type Flat<'a> = Option<&'a mut Vec<(String, Node)>>;

/// The serializer of a value to a [`Node`], or of a flattened value (`#[serde(flatten)]`, serde's
/// `FlatMapSerializer`) into the entries of the map of its struct (then the node is null).
pub struct Serializer<'a> {
    flat: Flat<'a>,
}

/// The elements of a sequence, a tuple and a tuple struct.
pub struct Seq<'a> {
    items: Vec<Node>,
    flat: Flat<'a>,
}

/// The elements of a tuple variant.
pub struct TupleVariant<'a> {
    variant: &'static str,
    items: Vec<Node>,
    flat: Flat<'a>,
}

/// The entries of a map and a struct.
pub struct Map<'a> {
    entries: Vec<(String, Node)>,
    key: Option<String>,
    flat: Flat<'a>,
}

/// The fields of a struct variant.
pub struct StructVariant<'a> {
    variant: &'static str,
    entries: Vec<(String, Node)>,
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
fn done(flat: Flat<'_>, node: Node) -> Result<Node, Error> {
    match (flat, node) {
        (None, node) => Ok(node),
        (Some(entries), Node::Object(more)) => {
            entries.extend(more);
            Ok(Node::Null)
        }
        (Some(_), Node::Null) => Ok(Node::Null),
        (Some(_), _) => Err(Error::custom("can only flatten structs and maps")),
    }
}

fn node_of<T: ?Sized + Serialize>(value: &T) -> Result<Node, Error> {
    value.serialize(Serializer { flat: None })
}

fn variant_node(variant: &'static str, value: Node) -> Node {
    Node::Object(vec![(variant.to_string(), value)])
}

fn float(value: f64) -> Node {
    // serde_json writes the non-finite ones as null
    if value.is_finite() { Node::F64(value) } else { Node::Null }
}

impl<'a> ser::Serializer for Serializer<'a> {
    type Ok = Node;
    type Error = Error;
    type SerializeSeq = Seq<'a>;
    type SerializeTuple = Seq<'a>;
    type SerializeTupleStruct = Seq<'a>;
    type SerializeTupleVariant = TupleVariant<'a>;
    type SerializeMap = Map<'a>;
    type SerializeStruct = Map<'a>;
    type SerializeStructVariant = StructVariant<'a>;

    fn serialize_bool(self, v: bool) -> Result<Node, Error> {
        done(self.flat, Node::Bool(v))
    }

    fn serialize_i8(self, v: i8) -> Result<Node, Error> {
        done(self.flat, Node::I64(v as i64))
    }

    fn serialize_i16(self, v: i16) -> Result<Node, Error> {
        done(self.flat, Node::I64(v as i64))
    }

    fn serialize_i32(self, v: i32) -> Result<Node, Error> {
        done(self.flat, Node::I64(v as i64))
    }

    fn serialize_i64(self, v: i64) -> Result<Node, Error> {
        done(self.flat, Node::I64(v))
    }

    fn serialize_u8(self, v: u8) -> Result<Node, Error> {
        done(self.flat, Node::U64(v as u64))
    }

    fn serialize_u16(self, v: u16) -> Result<Node, Error> {
        done(self.flat, Node::U64(v as u64))
    }

    fn serialize_u32(self, v: u32) -> Result<Node, Error> {
        done(self.flat, Node::U64(v as u64))
    }

    fn serialize_u64(self, v: u64) -> Result<Node, Error> {
        done(self.flat, Node::U64(v))
    }

    fn serialize_f32(self, v: f32) -> Result<Node, Error> {
        done(self.flat, float(v as f64))
    }

    fn serialize_f64(self, v: f64) -> Result<Node, Error> {
        done(self.flat, float(v))
    }

    fn serialize_char(self, v: char) -> Result<Node, Error> {
        done(self.flat, Node::String(v.to_string()))
    }

    fn serialize_str(self, v: &str) -> Result<Node, Error> {
        done(self.flat, Node::String(v.to_string()))
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<Node, Error> {
        done(self.flat, Node::Array(v.iter().map(|&b| Node::U64(b as u64)).collect()))
    }

    fn serialize_none(self) -> Result<Node, Error> {
        done(self.flat, Node::Null)
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<Node, Error> {
        done(self.flat, node_of(value)?)
    }

    fn serialize_unit(self) -> Result<Node, Error> {
        done(self.flat, Node::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Node, Error> {
        done(self.flat, Node::Null)
    }

    fn serialize_unit_variant(self, _name: &'static str, _index: u32, variant: &'static str) -> Result<Node, Error> {
        done(self.flat, Node::String(variant.to_string()))
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _name: &'static str, value: &T) -> Result<Node, Error> {
        done(self.flat, node_of(value)?)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Node, Error> {
        done(self.flat, variant_node(variant, node_of(value)?))
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Seq<'a>, Error> {
        Ok(Seq { items: Vec::with_capacity(len.unwrap_or(0)), flat: self.flat })
    }

    fn serialize_tuple(self, len: usize) -> Result<Seq<'a>, Error> {
        Ok(Seq { items: Vec::with_capacity(len), flat: self.flat })
    }

    fn serialize_tuple_struct(self, _name: &'static str, len: usize) -> Result<Seq<'a>, Error> {
        Ok(Seq { items: Vec::with_capacity(len), flat: self.flat })
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<TupleVariant<'a>, Error> {
        Ok(TupleVariant { variant, items: Vec::with_capacity(len), flat: self.flat })
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Map<'a>, Error> {
        Ok(Map { entries: Vec::new(), key: None, flat: self.flat })
    }

    fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Map<'a>, Error> {
        Ok(Map { entries: Vec::new(), key: None, flat: self.flat })
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<StructVariant<'a>, Error> {
        Ok(StructVariant { variant, entries: Vec::new(), flat: self.flat })
    }
}

impl ser::SerializeSeq for Seq<'_> {
    type Ok = Node;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(node_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Node, Error> {
        done(self.flat, Node::Array(self.items))
    }
}

impl ser::SerializeTuple for Seq<'_> {
    type Ok = Node;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(node_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Node, Error> {
        done(self.flat, Node::Array(self.items))
    }
}

impl ser::SerializeTupleStruct for Seq<'_> {
    type Ok = Node;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(node_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Node, Error> {
        done(self.flat, Node::Array(self.items))
    }
}

impl ser::SerializeTupleVariant for TupleVariant<'_> {
    type Ok = Node;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(node_of(value)?);
        Ok(())
    }

    fn end(self) -> Result<Node, Error> {
        done(self.flat, variant_node(self.variant, Node::Array(self.items)))
    }
}

/// The key of an entry of a map: a string, or a number or a bool as a string (serde_json's
/// `MapKeySerializer`).
fn key_of<T: ?Sized + Serialize>(key: &T) -> Result<String, Error> {
    match node_of(key)? {
        Node::String(s) => Ok(s),
        Node::U64(n) => Ok(n.to_string()),
        Node::I64(n) => Ok(n.to_string()),
        Node::Bool(b) => Ok(b.to_string()),
        _ => Err(Error::custom("key must be a string")),
    }
}

impl ser::SerializeMap for Map<'_> {
    type Ok = Node;
    type Error = Error;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Error> {
        self.key = Some(key_of(key)?);
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        let key = self.key.take().expect("serialize_value called before serialize_key");
        self.entries.push((key, node_of(value)?));
        Ok(())
    }

    fn end(self) -> Result<Node, Error> {
        done(self.flat, Node::Object(self.entries))
    }
}

impl ser::SerializeStruct for Map<'_> {
    type Ok = Node;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Result<(), Error> {
        self.entries.push((key.to_string(), node_of(value)?));
        Ok(())
    }

    fn end(self) -> Result<Node, Error> {
        done(self.flat, Node::Object(self.entries))
    }
}

impl ser::SerializeStructVariant for StructVariant<'_> {
    type Ok = Node;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Result<(), Error> {
        self.entries.push((key.to_string(), node_of(value)?));
        Ok(())
    }

    fn end(self) -> Result<Node, Error> {
        done(self.flat, variant_node(self.variant, Node::Object(self.entries)))
    }
}

/// How the JSON is written: compact, or pretty with the indent and the line ending.
struct Style {
    indent: &'static str,
    eol: &'static str,
    pretty: bool,
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                const HEX: &[u8; 16] = b"0123456789abcdef";
                out.push_str("\\u00");
                out.push(HEX[(c as usize) >> 4] as char);
                out.push(HEX[(c as usize) & 0xf] as char);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_line(out: &mut String, style: &Style, level: usize) {
    if style.pretty {
        out.push_str(style.eol);
        for _ in 0..level {
            out.push_str(style.indent);
        }
    }
}

fn write_node(out: &mut String, node: &Node, style: &Style, level: usize) {
    match node {
        Node::Null => out.push_str("null"),
        Node::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Node::U64(n) => out.push_str(&n.to_string()),
        Node::I64(n) => out.push_str(&n.to_string()),
        // serde_json writes a positive exponent with its sign (`1e+21`)
        Node::F64(f) => out.push_str(&format!("{f:?}").replace("e", "e+").replace("e+-", "e-")),
        Node::String(s) => write_string(out, s),
        Node::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_line(out, style, level + 1);
                write_node(out, item, style, level + 1);
            }
            if !items.is_empty() {
                write_line(out, style, level);
            }
            out.push(']');
        }
        Node::Object(entries) => {
            out.push('{');
            for (i, (key, value)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_line(out, style, level + 1);
                write_string(out, key);
                out.push_str(if style.pretty { ": " } else { ":" });
                write_node(out, value, style, level + 1);
            }
            if !entries.is_empty() {
                write_line(out, style, level);
            }
            out.push('}');
        }
    }
}

fn write(node: &Node, style: Style) -> String {
    let mut out = String::new();
    write_node(&mut out, node, &style, 0);
    out
}

const COMPACT: Style = Style { indent: "", eol: "", pretty: false };
const PRETTY: Style = Style { indent: "  ", eol: "\n", pretty: true };

/// The value as compact JSON (`serde_json::to_string`).
pub fn to_string<T: ?Sized + Serialize>(value: &T) -> Result<String, Error> {
    Ok(write(&node_of(value)?, COMPACT))
}

/// The value as pretty JSON (`serde_json::to_string_pretty`).
pub fn to_string_pretty<T: ?Sized + Serialize>(value: &T) -> Result<String, Error> {
    Ok(write(&node_of(value)?, PRETTY))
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
    let eol = if cfg!(windows) { "\r\n" } else { "\n" };
    let node = node_of(value).map_err(std::io::Error::from)?;
    Ok(write(&node, Style { indent: "  ", eol, pretty: true }).into_bytes())
}

/// The value as a serde_json `Value` (`serde_json::to_value`).
pub fn to_value<T: Serialize>(value: T) -> Result<serde_json::Value, Error> {
    Ok(into_value(node_of(&value)?))
}

fn into_value(node: Node) -> serde_json::Value {
    use serde_json::Value;
    match node {
        Node::Null => Value::Null,
        Node::Bool(b) => Value::Bool(b),
        Node::U64(n) => Value::from(n),
        Node::I64(n) => Value::from(n),
        Node::F64(f) => Value::from(f),
        Node::String(s) => Value::String(s),
        Node::Array(items) => Value::Array(items.into_iter().map(into_value).collect()),
        Node::Object(entries) => Value::Object(entries.into_iter().map(|(k, v)| (k, into_value(v))).collect()),
    }
}

/// `Display` of serde_json's `Value`: compact, or pretty with `{:#}`.
pub fn fmt_value(value: &serde_json::Value, f: &mut core::fmt::Formatter) -> core::fmt::Result {
    let node = Node::of_value(value);
    f.write_str(&write(&node, if f.alternate() { PRETTY } else { COMPACT }))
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
        assert!(matches!(serde_core::Serialize::serialize(&rest, super::Serializer::flat(&mut map)), Ok(crate::Node::Null)));
        assert!(serde_core::Serialize::serialize(&1, super::Serializer::flat(&mut map)).is_err());
        let node = map.end().unwrap();
        assert_eq!(super::into_value(node), json!({"a": 1, "b": 2, "c": [3]}));
    }

    struct Fmt<'a>(&'a serde_json::Value);

    impl core::fmt::Display for Fmt<'_> {
        fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
            super::fmt_value(self.0, f)
        }
    }
}
