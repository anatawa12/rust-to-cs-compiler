//! The expansions of serde_derive, transpiled as they are, with the real serde (the facade) and
//! serde_json.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Point {
    x: u32,
    y: u32,
}

#[cfg_attr(test, test)]
pub fn test_struct() {
    let point = Point { x: 1, y: 2 };
    let json = serde_json::to_string(&point).unwrap();
    assert!(json == r#"{"x":1,"y":2}"#);
    let parsed: Point = serde_json::from_str(r#"{"y":4,"x":3}"#).unwrap();
    assert!(parsed == Point { x: 3, y: 4 });
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Pair(u32, u32);

// the transpiler drops `visit_seq` of the visitor of a struct with named fields, so a sequence is
// rejected in C# (serde accepts one); a tuple struct is still read from a sequence
#[cfg_attr(test, test)]
pub fn test_struct_from_sequence() {
    let point = serde_json::from_str::<Point>("[1,2]");
    if cfg!(r2cs) {
        let message = point.unwrap_err().to_string();
        let expected = if cfg!(r2cs_serde_json) { "expected an object" } else { "invalid type: sequence, expected struct Point" };
        assert!(message.starts_with(expected));
    } else {
        assert!(point.unwrap() == Point { x: 1, y: 2 });
    }
    let pair: Pair = serde_json::from_str("[3,4]").unwrap();
    assert!(pair == Pair(3, 4));
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Package {
    display_name: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(rename = "kind")]
    package_kind: Kind,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub enum Kind {
    Tool,
    #[serde(rename = "lib")]
    Library,
}

#[cfg_attr(test, test)]
pub fn test_attributes() {
    let package = Package {
        display_name: "A".to_string(),
        tags: vec!["x".to_string()],
        url: None,
        package_kind: Kind::Library,
    };
    let json = serde_json::to_string(&package).unwrap();
    assert!(json == r#"{"displayName":"A","tags":["x"],"kind":"lib"}"#);
    let parsed: Package =
        serde_json::from_str(r#"{"displayName":"B","url":"u","kind":"Tool","extra":1}"#).unwrap();
    assert!(
        parsed
            == Package {
                display_name: "B".to_string(),
                tags: vec![],
                url: Some("u".to_string()),
                package_kind: Kind::Tool,
            }
    );
    assert!(serde_json::from_str::<Package>(r#"{"kind":"Tool"}"#).is_err());
}

// not with `--serde-json` (`Content`, the buffer of flatten and untagged, is not transpiled)
#[cfg(not(r2cs_serde_json))]
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct WithRest {
    name: String,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

// not with `--serde-json` (`Content`, the buffer of flatten and untagged, is not transpiled)
#[cfg(not(r2cs_serde_json))]
#[cfg_attr(test, test)]
pub fn test_flatten() {
    let parsed: WithRest = serde_json::from_str(r#"{"name":"n","a":1,"b":[true]}"#).unwrap();
    assert!(parsed.name == "n");
    assert!(parsed.rest.len() == 2);
    assert!(parsed.rest["a"] == serde_json::json!(1));
    let json = serde_json::to_string(&parsed).unwrap();
    assert!(json == r#"{"name":"n","a":1,"b":[true]}"#);
}

// not with `--serde-json` (`Content`, the buffer of flatten and untagged, is not transpiled)
#[cfg(not(r2cs_serde_json))]
#[derive(Deserialize, Debug, PartialEq)]
pub struct WithRestAlias {
    #[serde(alias = "title")]
    name: String,
    count: u32,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

// not with `--serde-json` (`Content`, the buffer of flatten and untagged, is not transpiled)
#[cfg(not(r2cs_serde_json))]
#[cfg_attr(test, test)]
pub fn test_flatten_identifiers() {
    // an alias, and an escaped key (`visit_str`, not `visit_borrowed_str`)
    let parsed: WithRestAlias = serde_json::from_str(r#"{"title":"t","c\u006fx":2,"count":3,"nam":4}"#).unwrap();
    assert!(parsed.name == "t");
    assert!(parsed.count == 3);
    assert!(parsed.rest.len() == 2);
    assert!(parsed.rest["cox"] == serde_json::json!(2));
    assert!(parsed.rest["nam"] == serde_json::json!(4));
    // an escaped name of a field is the field
    let parsed: WithRestAlias = serde_json::from_str(r#"{"n\u0061me":"n","count":1}"#).unwrap();
    assert!(parsed.name == "n");
    assert!(parsed.rest.is_empty());
    let error = serde_json::from_str::<WithRestAlias>(r#"{"name":"a","count":1,"title":"b"}"#).unwrap_err();
    assert!(error.to_string().starts_with("duplicate field `name`"));
    let error = serde_json::from_str::<WithRestAlias>(r#"{"name":"a"}"#).unwrap_err();
    assert!(error.to_string().starts_with("missing field `count`"));
}

// not with `--serde-json` (`Content`, the buffer of flatten and untagged, is not transpiled)
#[cfg(not(r2cs_serde_json))]
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(untagged)]
pub enum StringOrList {
    One(String),
    Many(Vec<String>),
}

// not with `--serde-json` (`Content`, the buffer of flatten and untagged, is not transpiled)
#[cfg(not(r2cs_serde_json))]
#[cfg_attr(test, test)]
pub fn test_untagged() {
    let one: StringOrList = serde_json::from_str(r#""a""#).unwrap();
    assert!(one == StringOrList::One("a".to_string()));
    let many: StringOrList = serde_json::from_str(r#"["a","b"]"#).unwrap();
    assert!(many == StringOrList::Many(vec!["a".to_string(), "b".to_string()]));
    assert!(serde_json::to_string(&many).unwrap() == r#"["a","b"]"#);
}

#[derive(serde_repr::Serialize_repr, serde_repr::Deserialize_repr, Debug, PartialEq)]
#[repr(u8)]
pub enum Level {
    Low = 1,
    High = 5,
}

#[cfg_attr(test, test)]
pub fn test_repr() {
    assert!(serde_json::to_string(&Level::High).unwrap() == "5");
    let level: Level = serde_json::from_str("1").unwrap();
    assert!(level == Level::Low);
    assert!(serde_json::from_str::<Level>("2").is_err());
}

fn non_empty<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let value = String::deserialize(deserializer)?;
    Ok(if value.is_empty() { None } else { Some(value) })
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct WithFn {
    #[serde(default, deserialize_with = "non_empty")]
    name: Option<String>,
}

#[cfg_attr(test, test)]
pub fn test_deserialize_with() {
    let a: WithFn = serde_json::from_str(r#"{"name":""}"#).unwrap();
    assert!(a.name.is_none());
    let b: WithFn = serde_json::from_str(r#"{"name":"x"}"#).unwrap();
    assert!(b.name == Some("x".to_string()));
    let c: WithFn = serde_json::from_str("{}").unwrap();
    assert!(c.name.is_none());
}

// the wrappers of the same function and type share a witness in C#, those in another module with
// a function of the same name do not
#[derive(Deserialize, Debug, PartialEq)]
pub struct WithFnTwice {
    #[serde(default, deserialize_with = "non_empty")]
    first: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    second: Option<String>,
}

pub mod other_non_empty {
    use serde::Deserialize;

    // the same name as the function outside, but in brackets
    fn non_empty<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
        let value = String::deserialize(deserializer)?;
        Ok(if value.is_empty() { None } else { Some(format!("<{value}>")) })
    }

    #[derive(Deserialize, Debug, PartialEq)]
    pub struct WithOtherFn {
        #[serde(default, deserialize_with = "non_empty")]
        pub name: Option<String>,
    }
}

#[cfg_attr(test, test)]
pub fn test_deserialize_with_shared() {
    let a: WithFnTwice = serde_json::from_str(r#"{"first":"","second":"y"}"#).unwrap();
    assert!(a.first.is_none());
    assert!(a.second == Some("y".to_string()));
    let b: WithFn = serde_json::from_str(r#"{"name":"x"}"#).unwrap();
    assert!(b.name == Some("x".to_string()));
    let c: other_non_empty::WithOtherFn = serde_json::from_str(r#"{"name":"x"}"#).unwrap();
    assert!(c.name == Some("<x>".to_string()));
    let d: other_non_empty::WithOtherFn = serde_json::from_str(r#"{"name":""}"#).unwrap();
    assert!(d.name.is_none());
}

// derives in a declarative macro's expansion (as vrc-get's package_manifest): two structs from a
// call, and two calls
macro_rules! two_structs {
    ($a:ident, $b:ident) => {
        #[derive(Serialize, Deserialize, Debug, PartialEq)]
        pub struct $a {
            value: u32,
        }
        #[derive(Serialize, Deserialize, Debug, PartialEq)]
        pub struct $b {
            #[serde(default)]
            name: String,
        }
    };
}
two_structs!(MacroA, MacroB);
two_structs!(MacroC, MacroD);

#[cfg_attr(test, test)]
pub fn test_in_macro() {
    let a: MacroA = serde_json::from_str(r#"{"value":3}"#).unwrap();
    assert!(a == MacroA { value: 3 });
    let d: MacroD = serde_json::from_str("{}").unwrap();
    assert!(d == MacroD { name: String::new() });
    assert!(serde_json::to_string(&MacroC { value: 1 }).unwrap() == r#"{"value":1}"#);
    assert!(serde_json::to_string(&MacroB { name: "b".to_string() }).unwrap() == r#"{"name":"b"}"#);
}

// Derives of types in a fn body (the unnamed consts of their expansions are in the body), as
// vrc-get-vpm's `load_located_editors`
#[cfg_attr(test, test)]
pub fn test_in_fn_body() {
    #[derive(Deserialize)]
    struct Editor {
        version: String,
        #[serde(default)]
        architecture: Option<String>,
    }
    #[derive(Deserialize)]
    struct Editors {
        #[serde(default)]
        data: Vec<Editor>,
    }
    let parsed: Editors =
        serde_json::from_str(r#"{"data":[{"version":"2022.3.22f1"},{"version":"6000.0.1f1","architecture":"arm64"}]}"#)
            .unwrap();
    assert!(parsed.data.len() == 2);
    assert!(parsed.data[0].version == "2022.3.22f1");
    assert!(parsed.data[0].architecture.is_none());
    assert!(parsed.data[1].architecture.as_deref() == Some("arm64"));
    let empty: Editors = serde_json::from_str("{}").unwrap();
    assert!(empty.data.is_empty());
}

// the identifiers of the fields and the variants are `uint`s in C#, read by `deserialize_identifier`
// of the runtime (`exstd/r2cs_serde`), with the error messages of serde_derive's visitors
#[derive(Deserialize, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub struct Renamed {
    first_name: u32,
    #[serde(rename = "LAST", alias = "last")]
    last_name: u32,
}

#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Strict {
    a: u32,
    b: u32,
}

#[derive(Deserialize, Debug, PartialEq)]
pub enum Variant {
    First,
    #[serde(alias = "two")]
    Second(u32),
}

#[derive(Deserialize, Debug, PartialEq)]
pub enum WithOther {
    Known,
    #[serde(other)]
    Unknown,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct Keyed {
    variant: Variant,
}

/// Whether the error is the one expected of serde_derive, or with `--serde-json` the first part of
/// it, without the names expected and the position.
fn same_error(error: serde_json::Error, expected: &str) -> bool {
    let expected = match expected.split_once(',') {
        Some((unexpected, _)) if cfg!(r2cs_serde_json) => unexpected,
        _ => expected,
    };
    error.to_string() == expected
}

#[cfg_attr(test, test)]
pub fn test_identifiers() {
    let parsed: Renamed = serde_json::from_str(r#"{"first-name":1,"LAST":2,"x":3}"#).unwrap();
    assert!(parsed == Renamed { first_name: 1, last_name: 2 });
    let parsed: Renamed = serde_json::from_str(r#"{"last":4,"first-name":5}"#).unwrap();
    assert!(parsed == Renamed { first_name: 5, last_name: 4 });
    // (r2cs_json does not look for a duplicate field)
    #[cfg(not(r2cs_serde_json))]
    {
        let error = serde_json::from_str::<Renamed>(r#"{"first-name":1,"first-name":1}"#).unwrap_err();
        assert!(same_error(error, "duplicate field `first-name` at line 1 column 28"));
    }

    let parsed: Strict = serde_json::from_str(r#"{"b":1,"a":2}"#).unwrap();
    assert!(parsed == Strict { a: 2, b: 1 });
    let error = serde_json::from_str::<Strict>(r#"{"a":1,"c":2,"b":3}"#).unwrap_err();
    assert!(same_error(error, "unknown field `c`, expected `a` or `b` at line 1 column 10"));

    let parsed: Keyed = serde_json::from_str(r#"{"variant":"First"}"#).unwrap();
    assert!(parsed == Keyed { variant: Variant::First });
    let parsed: Keyed = serde_json::from_str(r#"{"variant":{"two":3}}"#).unwrap();
    assert!(parsed == Keyed { variant: Variant::Second(3) });
    let error = serde_json::from_str::<Variant>(r#""Third""#).unwrap_err();
    assert!(same_error(error, "unknown variant `Third`, expected one of `First`, `Second`, `two` at line 1 column 7"));

    let parsed: Vec<WithOther> = serde_json::from_str(r#"["Known","Other"]"#).unwrap();
    assert!(parsed == vec![WithOther::Known, WithOther::Unknown]);

    // the indexes, through serde_value (serde_json reads keys as strings)
    #[cfg(not(r2cs_serde_json))]
    identifiers_through_serde_value();
}

// not with `--serde-json` (serde_value's deserializer is not transpiled)
#[cfg(not(r2cs_serde_json))]
fn identifiers_through_serde_value() {
    let map = |entries: &[(u64, u32)]| {
        let mut map = std::collections::BTreeMap::new();
        for &(key, value) in entries {
            map.insert(serde_value::Value::U64(key), serde_value::Value::U32(value));
        }
        serde_value::Value::Map(map)
    };
    let value = |n: u64| map(&[(n, 7)]);
    let parsed = Strict::deserialize(map(&[(0, 1), (1, 2)])).unwrap();
    assert!(parsed == Strict { a: 1, b: 2 });
    let error = Strict::deserialize(value(2)).unwrap_err();
    assert!(error.to_string() == "Invalid value integer `2`. Expected field index 0 <= i < 2");
    let error = Variant::deserialize(value(5)).unwrap_err();
    assert!(error.to_string() == "Invalid value integer `5`. Expected variant index 0 <= i < 2");
    let parsed = Variant::deserialize(value(1)).unwrap();
    assert!(parsed == Variant::Second(7));
}

/// Fields with `r2cs_skip`: the derived impls do not use them, and the `flatten` field keeps
/// their values. Only with `--serde-json`: serde_derive's expansion reads every field.
pub mod skipped_fields {
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
    #[serde(rename_all = "camelCase")]
    pub struct WithSkipped {
        used: String,
        #[cfg_attr(all(r2cs, r2cs_serde_json), r2cs_skip)]
        unused: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(all(r2cs, r2cs_serde_json), r2cs_skip)]
        unused_option: Option<u32>,
        #[serde(flatten)]
        rest: serde_json::Map<String, serde_json::Value>,
    }

    #[cfg_attr(test, test)]
    pub fn test_skipped_fields() {
        let json = r#"{"used":"a","unused":1,"unusedOption":2,"other":3}"#;
        let parsed: WithSkipped = serde_json::from_str(json).unwrap();
        assert!(parsed.used == "a");
        assert!(parsed.clone() == parsed);
        let written = serde_json::to_string(&parsed).unwrap();
        let reread: serde_json::Value = serde_json::from_str(&written).unwrap();
        let original: serde_json::Value = serde_json::from_str(json).unwrap();
        assert!(reread == original);
        assert!(WithSkipped::default().used.is_empty());
    }
}
