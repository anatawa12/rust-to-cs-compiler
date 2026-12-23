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
        assert!(message.starts_with("invalid type: sequence, expected struct Point"));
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

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct WithRest {
    name: String,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

#[cfg_attr(test, test)]
pub fn test_flatten() {
    let parsed: WithRest = serde_json::from_str(r#"{"name":"n","a":1,"b":[true]}"#).unwrap();
    assert!(parsed.name == "n");
    assert!(parsed.rest.len() == 2);
    assert!(parsed.rest["a"] == serde_json::json!(1));
    let json = serde_json::to_string(&parsed).unwrap();
    assert!(json == r#"{"name":"n","a":1,"b":[true]}"#);
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(untagged)]
pub enum StringOrList {
    One(String),
    Many(Vec<String>),
}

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
