//! The behavior of serde_json, serde_path_to_error and serde-value that vrc-get-vpm relies on: in
//! C#, the real ones of vrc-get-ws. With `--serde-json`, a `Value` is a value of SimpleJson (with the
//! methods that vrc-get-vpm uses), and the errors have only a short message.

use serde::{Deserialize, Serialize};
use serde_json::error::Category;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io;

// parse

#[cfg_attr(test, test)]
pub fn test_parse_value() {
    let value: Value = serde_json::from_str(
        r#" { "null": null, "true": true, "false": false, "int": -12, "float": 1.5,
              "array": [1, "two"], "object": { "nested": "x" } } "#,
    )
    .unwrap();
    let object = value.as_object().unwrap();
    assert!(object.len() == 7);
    assert!(object.get("null") == Some(&Value::Null));
    assert!(object.get("true") == Some(&Value::Bool(true)));
    assert!(object.get("false").and_then(|x| x.as_bool()) == Some(false));
    assert!(object.get("int").and_then(|x| x.as_i64()) == Some(-12));
    assert!(object.get("int").and_then(|x| x.as_u64()) == None);
    assert!(object.get("float").and_then(|x| x.as_f64()) == Some(1.5));
    let nested = object.get("object").and_then(|x| x.as_object()).and_then(|x| x.get("nested"));
    assert!(nested.and_then(|x| x.as_str()) == Some("x"));
    assert!(object.get("missing").is_none());
    let array: Vec<Value> = serde_json::from_str(r#"[1, "two", [], {}]"#).unwrap();
    assert!(array.len() == 4);
    assert!(array[1].as_str() == Some("two"));
    assert!(array[2].as_object().is_none());
    assert!(array[3].as_object().is_some_and(|x| x.is_empty()));
}

#[cfg_attr(test, test)]
pub fn test_parse_order() {
    // preserve_order: the keys are in the order of the source
    let value: Value = serde_json::from_str(r#"{"b": 1, "a": 2, "c": 3}"#).unwrap();
    assert!(serde_json::to_string(&value).unwrap() == r#"{"b":1,"a":2,"c":3}"#);
}

#[cfg_attr(test, test)]
pub fn test_parse_strings() {
    let strings: Vec<String> = serde_json::from_str(
        r#"["a\"b\\c\/d", "\n\r\t\b\f", "\u00e9\u3042", "\ud83d\ude00", "é😀"]"#,
    )
    .unwrap();
    assert!(strings[0] == "a\"b\\c/d");
    assert!(strings[1] == "\n\r\t\u{8}\u{c}");
    assert!(strings[2] == "éあ");
    assert!(strings[3] == "😀");
    assert!(strings[4] == "é😀");
}

#[cfg_attr(test, test)]
pub fn test_parse_numbers() {
    let numbers: Vec<Value> = serde_json::from_str(
        "[0, -0, 18446744073709551615, -9223372036854775808, 1e3, 2.5E-1, -0.0]",
    )
    .unwrap();
    assert!(numbers[0].as_u64() == Some(0));
    // `-0` is a float, and the largest are `u64`s (with `--serde-json`, an integer is an `i64`, or
    // else a float)
    if !cfg!(r2cs_serde_json) {
        assert!(numbers[1].as_i64().is_none());
        assert!(numbers[2].as_u64() == Some(u64::MAX));
    }
    assert!(numbers[1].as_f64() == Some(0.0));
    assert!(numbers[3].as_i64() == Some(i64::MIN));
    assert!(numbers[4].as_f64() == Some(1000.0));
    assert!(numbers[4].as_u64().is_none());
    assert!(numbers[5].as_f64() == Some(0.25));
    assert!(numbers[6].as_f64() == Some(0.0));
}

#[cfg_attr(test, test)]
pub fn test_from_slice() {
    let value: Value = serde_json::from_slice(br#"{"key": "value"}"#).unwrap();
    assert!(value.as_object().and_then(|x| x.get("key")).and_then(|x| x.as_str()) == Some("value"));
    // invalid UTF-8 in a string
    let error = serde_json::from_slice::<Value>(b"\"\xff\"").unwrap_err();
    assert!(cfg!(r2cs_serde_json) || matches!(error.classify(), Category::Syntax));
}

#[cfg_attr(test, test)]
pub fn test_syntax_errors() {
    for json in ["", "{\"a\": ", "[1, 2", "{\"a\" 1}", "tru", "nul!", "1 2", "]", "{a: 1}"] {
        assert!(serde_json::from_str::<Value>(json).is_err());
    }
}

// errors

#[cfg(not(r2cs_serde_json))]
fn category(json: &str) -> Category {
    serde_json::from_str::<Value>(json).unwrap_err().classify()
}

#[cfg(not(r2cs_serde_json))]
#[cfg_attr(test, test)]
pub fn test_error_categories() {
    assert!(category("") == Category::Eof);
    assert!(category("{\"a\": ") == Category::Eof);
    assert!(category("[1, 2") == Category::Eof);
    assert!(category("{\"a\" 1}") == Category::Syntax);
    assert!(category("[1,]") == Category::Syntax);
    assert!(category("tru") == Category::Eof);
    assert!(category("nul!") == Category::Syntax);
    assert!(category("1 2") == Category::Syntax);
    let error = serde_json::from_str::<u8>("300").unwrap_err();
    assert!(matches!(error.classify(), Category::Data));
    let error = serde_json::from_str::<String>("1").unwrap_err();
    assert!(error.is_data());
}

#[cfg(not(r2cs_serde_json))]
#[cfg_attr(test, test)]
pub fn test_error_messages() {
    let error = serde_json::from_str::<Value>("{\n  \"a\": 1,\n  \"b\" 2\n}").unwrap_err();
    assert!(error.line() == 3);
    assert!(error.column() == 7);
    assert!(error.to_string() == "expected `:` at line 3 column 7");
    let error = serde_json::from_str::<Value>("[1] x").unwrap_err();
    assert!(error.to_string() == "trailing characters at line 1 column 5");
    let error = serde_json::from_str::<Value>("[1").unwrap_err();
    assert!(error.to_string() == "EOF while parsing a list at line 1 column 2");
}

#[cfg_attr(test, test)]
pub fn test_data_error() {
    let error = serde_json::from_str::<bool>("\"yes\"").unwrap_err();
    assert!(matches!(error.classify(), Category::Data));
    assert!(same_error(error, "a boolean", "invalid type: string \"yes\", expected a boolean at line 1 column 5"));
}

#[cfg_attr(test, test)]
pub fn test_error_into_io() {
    let error = serde_json::from_str::<Value>("[").unwrap_err();
    let io_error: io::Error = error.into();
    let eof = if cfg!(r2cs_serde_json) { io::ErrorKind::InvalidData } else { io::ErrorKind::UnexpectedEof };
    assert!(io_error.kind() == eof);
    let error = serde_json::from_str::<Value>("]").unwrap_err();
    let io_error: io::Error = error.into();
    assert!(io_error.kind() == io::ErrorKind::InvalidData);
}

// serialize

#[cfg_attr(test, test)]
pub fn test_to_string() {
    let value: Value = serde_json::from_str(
        r#"{"s": "a\"b\u0001é", "n": [1, -2, 1.5, null, true], "o": {}, "a": []}"#,
    )
    .unwrap();
    let json = serde_json::to_string(&value).unwrap();
    assert!(json == r#"{"s":"a\"b\u0001é","n":[1,-2,1.5,null,true],"o":{},"a":[]}"#);
}

#[cfg_attr(test, test)]
pub fn test_to_string_pretty() {
    let value: Value = serde_json::from_str(r#"{"a": [1, {"b": null}], "c": {}, "d": []}"#).unwrap();
    let json = serde_json::to_string_pretty(&value).unwrap();
    let expected = "{\n  \"a\": [\n    1,\n    {\n      \"b\": null\n    }\n  ],\n  \"c\": {},\n  \"d\": []\n}";
    assert!(json == expected);
    let bytes = serde_json::to_vec_pretty(&value).unwrap();
    assert!(bytes == expected.as_bytes());
}

// the text of floats is not the same as serde_json's for every value (`1e16` is `1e+16` in
// serde_json), but the value is
#[cfg_attr(test, test)]
pub fn test_floats() {
    let json = serde_json::to_string(&vec![0.5, 100.0, 0.1, -2.25, f64::NAN]).unwrap();
    assert!(json == "[0.5,100.0,0.1,-2.25,null]");
    // (without `float_roundtrip`, serde_json may read extreme values 1 ULP off)
    let values = vec![0.0, 1e16, 1e-5, 123456.789, 1e100, 2.5e-50];
    let json = serde_json::to_string(&values).unwrap();
    assert!(serde_json::from_str::<Vec<f64>>(&json).unwrap() == values);
    let value: Value = serde_json::from_str("[1e16, 0.00001, 2.5]").unwrap();
    let round_trip: Value = serde_json::from_str(&value.to_string()).unwrap();
    assert!(round_trip == value);
}

// a formatter writing CRLF, as vrc-get-vpm's (`utils/crlf_json_formatter.rs`)
struct CrlfFormatter {
    indent: usize,
    has_value: bool,
}

impl CrlfFormatter {
    fn indent<W: ?Sized + io::Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b"\r\n")?;
        for _ in 0..self.indent {
            writer.write_all(b"  ")?;
        }
        Ok(())
    }
}

impl serde_json::ser::Formatter for CrlfFormatter {
    fn begin_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.indent += 1;
        self.has_value = false;
        writer.write_all(b"[")
    }

    fn end_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.indent -= 1;
        if self.has_value {
            self.indent(writer)?;
        }
        writer.write_all(b"]")
    }

    fn begin_array_value<W: ?Sized + io::Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        if !first {
            writer.write_all(b",")?;
        }
        self.indent(writer)
    }

    fn end_array_value<W: ?Sized + io::Write>(&mut self, _writer: &mut W) -> io::Result<()> {
        self.has_value = true;
        Ok(())
    }

    fn begin_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.indent += 1;
        self.has_value = false;
        writer.write_all(b"{")
    }

    fn end_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.indent -= 1;
        if self.has_value {
            self.indent(writer)?;
        }
        writer.write_all(b"}")
    }

    fn begin_object_key<W: ?Sized + io::Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        if !first {
            writer.write_all(b",")?;
        }
        self.indent(writer)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b": ")
    }

    fn end_object_value<W: ?Sized + io::Write>(&mut self, _writer: &mut W) -> io::Result<()> {
        self.has_value = true;
        Ok(())
    }
}

// not with `--serde-json` (serde_json's serializer of a writer is not transpiled)
#[cfg(not(r2cs_serde_json))]
#[cfg_attr(test, test)]
pub fn test_formatter() {
    let value: Value = serde_json::from_str(r#"{"a": [1, 2], "b": {}}"#).unwrap();
    let mut out = Vec::new();
    let formatter = CrlfFormatter {
        indent: 0,
        has_value: false,
    };
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    value.serialize(&mut serializer).unwrap();
    let json = String::from_utf8(out).unwrap();
    assert!(json == "{\r\n  \"a\": [\r\n    1,\r\n    2\r\n  ],\r\n  \"b\": {}\r\n}");
}

// typed

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    name: String,
    display_name: Option<String>,
    version: String,
    #[serde(default)]
    dependencies: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    keywords: Vec<String>,
}

#[cfg_attr(test, test)]
pub fn test_typed() {
    let manifest: Manifest = serde_json::from_str(
        r#"{"name": "com.example", "version": "1.0.0", "dependencies": {"com.dep": "2.0.0"},
            "unknown": [1, 2]}"#,
    )
    .unwrap();
    assert!(manifest.name == "com.example");
    assert!(manifest.display_name.is_none());
    assert!(manifest.dependencies.get("com.dep").map(|x| x.as_str()) == Some("2.0.0"));
    assert!(manifest.keywords.is_empty());
    let mut manifest = manifest;
    manifest.dependencies.clear();
    let json = serde_json::to_string(&manifest).unwrap();
    assert!(json == r#"{"name":"com.example","displayName":null,"version":"1.0.0","dependencies":{}}"#);
    let error = serde_json::from_str::<Manifest>(r#"{"name": "x"}"#).unwrap_err();
    assert!(error.to_string().starts_with("missing field `version`"));
}

#[cfg_attr(test, test)]
pub fn test_value_conversions() {
    let value: Value = serde_json::from_str(r#"{"name": "a", "version": "1", "keywords": ["k"]}"#).unwrap();
    let manifest: Manifest = serde_json::from_value(value).unwrap();
    assert!(manifest.keywords == vec!["k"]);
    let value = serde_json::to_value(&manifest).unwrap();
    let object = value.as_object().unwrap();
    assert!(object.get("displayName") == Some(&Value::Null));
    assert!(object.get("keywords").map(|x| x.to_string()).unwrap() == r#"["k"]"#);
    let error = serde_json::from_value::<Manifest>(Value::Bool(true)).unwrap_err();
    assert!(same_error(error, "an object", "invalid type: boolean `true`, expected struct Manifest"));
}

// Value

#[cfg_attr(test, test)]
pub fn test_value_edit() {
    let mut value: Value = serde_json::from_str(r#"{"dependencies": {"a": "1", "b": "2"}}"#).unwrap();
    let dependencies = value.as_object_mut().and_then(|x| x.get_mut("dependencies")).and_then(|x| x.as_object_mut()).unwrap();
    dependencies.insert("c".to_string(), Value::String("3".to_string()));
    // `insert` of an existing key keeps its place
    dependencies.insert("a".to_string(), Value::String("4".to_string()));
    assert!(dependencies.remove("b") == Some(Value::String("2".to_string())));
    assert!(serde_json::to_string(&value).unwrap() == r#"{"dependencies":{"a":"4","c":"3"}}"#);

    let mut map = Map::new();
    map.insert("x".to_string(), Value::Null);
    map.insert("y".to_string(), Value::from("s"));
    // `or_insert_with` of an existing key does not call the function
    map.entry("z").or_insert_with(|| Value::from(true));
    map.entry("y").or_insert_with(|| panic!("called"));
    let value = Value::Object(map);
    assert!(value.to_string() == r#"{"x":null,"y":"s","z":true}"#);
    assert!(value == serde_json::from_str::<Value>(r#"{"z": true, "y": "s", "x": null}"#).unwrap());
    assert!(value != serde_json::from_str::<Value>(r#"{"z": true, "y": "s"}"#).unwrap());

    // a clone, and what is read from a value, are not changed with it
    let mut value: Value = serde_json::from_str(r#"{"a": {"b": "c"}}"#).unwrap();
    let clone = value.clone();
    let read: Value = serde_json::from_value(value.clone()).unwrap();
    let inner = value.as_object_mut().and_then(|x| x.get_mut("a")).and_then(|x| x.as_object_mut()).unwrap();
    inner.insert("b".to_string(), Value::Bool(false));
    assert!(value.to_string() == r#"{"a":{"b":false}}"#);
    assert!(clone.to_string() == r#"{"a":{"b":"c"}}"#);
    assert!(read == clone);
}

// serde_path_to_error

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct Project {
    packages: Vec<Package>,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct Package {
    name: String,
    version: u32,
}

#[cfg_attr(test, test)]
pub fn test_path_to_error() {
    let json = br#"{"packages": [{"name": "a", "version": 1}, {"name": "b", "version": "x"}]}"#;
    let mut deserializer = serde_json::Deserializer::from_slice(json);
    let error = serde_path_to_error::deserialize::<_, Project>(&mut deserializer).unwrap_err();
    assert!(matches!(error.inner().classify(), Category::Data));
    // with `--serde-json`, the errors have no path (TODO: r2cs_json knows it)
    #[cfg(not(r2cs_serde_json))]
    {
        assert!(error.path().to_string() == "packages[1].version");
        assert!(error.to_string() == "packages[1].version: invalid type: string \"x\", expected u32 at line 1 column 71");
    }

    let value: Value = serde_json::from_slice(json).unwrap();
    let error = serde_path_to_error::deserialize::<_, Project>(&value).unwrap_err();
    #[cfg(not(r2cs_serde_json))]
    assert!(error.path().to_string() == "packages[1].version");
    assert!(same_error(error.into_inner(), "u32", "invalid type: string \"x\", expected u32"));
}

// serde-value: vrc-get-vpm buffers a manifest in a `Value` to skip the ones it cannot read

#[cfg_attr(test, test)]
pub fn test_serde_value() {
    let json = r#"{"name": "com.example.a", "version": "1.0.0", "dependencies": {"b": "1"}}"#;
    let value: serde_value::Value = serde_json::from_str(json).unwrap();
    let manifest: Manifest = Manifest::deserialize(value).unwrap();
    assert!(manifest.name == "com.example.a");
    assert!(manifest.version == "1.0.0");
    assert!(manifest.dependencies.len() == 1);
    let value: serde_value::Value = serde_json::from_str(r#"{"name": 1}"#).unwrap();
    assert!(Manifest::deserialize(value).is_err());
}

// the comparisons of `OrderedFloat`: NaN equals NaN and is greater than the others, and `-0.0`
// equals `0.0` (not with `--serde-json`, where a `Value` is the deserializer of r2cs_json)
#[cfg(not(r2cs_serde_json))]
#[cfg_attr(test, test)]
pub fn test_serde_value_floats() {
    use serde_value::Value;
    use std::collections::BTreeMap;
    assert!(Value::F64(f64::NAN) == Value::F64(f64::NAN));
    assert!(Value::F64(-0.0) == Value::F64(0.0));
    assert!(Value::F64(1.5) != Value::F64(2.5));
    assert!(Value::F64(1.5) < Value::F64(2.5));
    assert!(Value::F64(f64::INFINITY) < Value::F64(f64::NAN));
    assert!(Value::F32(f32::NAN) > Value::F32(1.0));
    // as the keys of a map
    let mut map = BTreeMap::new();
    map.insert(Value::F64(2.0), 2);
    map.insert(Value::F64(f64::NAN), 3);
    map.insert(Value::F64(-0.0), 0);
    map.insert(Value::F64(0.0), 1);
    let values: Vec<i32> = map.values().copied().collect();
    assert!(values == vec![1, 2, 3]);
}

/// Whether the error is the one expected of serde_json, or with `--serde-json`, that of another type
/// than `expected`, without the value and the position.
fn same_error(error: serde_json::Error, expected: &str, of_serde_json: &str) -> bool {
    let message = error.to_string();
    if cfg!(r2cs_serde_json) { message == format!("expected {expected}") } else { message == of_serde_json }
}

// a visitor of several kinds of values, each read by the method that the impl has

#[derive(Debug, PartialEq)]
enum Kinds {
    Null,
    Bool(bool),
    Unsigned(u64),
    Signed(i64),
    Text(String),
    Items(Vec<String>),
    Keys(Vec<String>),
}

impl<'de> Deserialize<'de> for Kinds {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
        use std::fmt;

        // the prefix of the text, to visit with a visitor that has a value
        struct KindsVisitor(&'static str);

        impl<'de> Visitor<'de> for KindsVisitor {
            type Value = Kinds;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("anything but a float")
            }

            fn visit_unit<E: Error>(self) -> Result<Kinds, E> {
                Ok(Kinds::Null)
            }

            fn visit_bool<E: Error>(self, v: bool) -> Result<Kinds, E> {
                Ok(Kinds::Bool(v))
            }

            fn visit_u64<E: Error>(self, v: u64) -> Result<Kinds, E> {
                Ok(Kinds::Unsigned(v))
            }

            fn visit_i64<E: Error>(self, v: i64) -> Result<Kinds, E> {
                Ok(Kinds::Signed(v))
            }

            fn visit_str<E: Error>(self, v: &str) -> Result<Kinds, E> {
                Ok(Kinds::Text(format!("{}{v}", self.0)))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Kinds, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<String>()? {
                    items.push(item);
                }
                Ok(Kinds::Items(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Kinds, A::Error> {
                let mut keys = Vec::new();
                while let Some((key, _)) = map.next_entry::<String, IgnoredAny>()? {
                    keys.push(key);
                }
                Ok(Kinds::Keys(keys))
            }
        }

        deserializer.deserialize_any(KindsVisitor("text "))
    }
}

#[cfg_attr(test, test)]
pub fn test_visit_kinds() {
    let kinds: Vec<Kinds> =
        serde_json::from_str(r#"[null, true, 1, -1, "a", ["b", "c"], {"d": 1, "e": [null]}]"#).unwrap();
    assert!(kinds.len() == 7);
    assert!(kinds[0] == Kinds::Null);
    assert!(kinds[1] == Kinds::Bool(true));
    assert!(kinds[2] == Kinds::Unsigned(1));
    assert!(kinds[3] == Kinds::Signed(-1));
    assert!(kinds[4] == Kinds::Text("text a".to_string()));
    assert!(kinds[5] == Kinds::Items(vec!["b".to_string(), "c".to_string()]));
    assert!(kinds[6] == Kinds::Keys(vec!["d".to_string(), "e".to_string()]));
    let error = serde_json::from_str::<Kinds>("1.5").unwrap_err();
    assert!(same_error(
        error,
        "anything but a float",
        "invalid type: floating point `1.5`, expected anything but a float at line 1 column 3"
    ));
    // the error of an element
    let error = serde_json::from_str::<Kinds>("[1]").unwrap_err();
    assert!(same_error(error, "a string", "invalid type: integer `1`, expected a string at line 1 column 2"));
}

// missing and null fields whose default is that of reading `None`
mod null_as_default {
    use serde::{Deserialize, Deserializer};

    fn default_if_none<'de, D, T>(de: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de> + Default,
    {
        <Option<T>>::deserialize(de).map(|x| x.unwrap_or_default())
    }

    #[derive(Deserialize)]
    struct Fields {
        #[serde(default)]
        option: Option<u32>,
        #[serde(default, deserialize_with = "default_if_none")]
        list: Vec<u32>,
    }

    #[cfg_attr(test, test)]
    pub fn test_null_as_default() {
        let missing: Fields = serde_json::from_str("{}").unwrap();
        assert!(missing.option.is_none() && missing.list.is_empty());
        let null: Fields = serde_json::from_str("{\"option\":null,\"list\":null}").unwrap();
        assert!(null.option.is_none() && null.list.is_empty());
        let given: Fields = serde_json::from_str("{\"option\":1,\"list\":[2]}").unwrap();
        assert!(given.option == Some(1) && given.list == vec![2]);
        assert!(serde_json::from_str::<Fields>("{\"list\":1}").is_err());
    }
}
