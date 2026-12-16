//! `{:?}`: derive(Debug) and Debug of builtin types and collections.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug)]
struct Record {
    name: String,
    count: u32,
    tags: Vec<&'static str>,
}

#[derive(Debug)]
struct Tuple(i64, bool);

#[derive(Debug)]
struct Unit;

#[derive(Debug)]
struct Empty {}

#[derive(Debug)]
enum Shape {
    Point,
    Circle(f64),
    Rect { width: u8, height: u8 },
}

#[derive(Debug)]
struct Generic<T> {
    value: T,
}

#[cfg_attr(test, test)]
pub fn test_derive() {
    let record = Record {
        name: "a".to_string(),
        count: 3,
        tags: vec!["x", "y"],
    };
    assert!(format!("{:?}", record) == r#"Record { name: "a", count: 3, tags: ["x", "y"] }"#);
    assert!(format!("{:?}", Tuple(-1, true)) == "Tuple(-1, true)");
    assert!(format!("{:?}", Unit) == "Unit");
    assert!(format!("{:?}", Empty {}) == "Empty");
    assert!(format!("{:?}", Shape::Point) == "Point");
    assert!(format!("{:?}", Shape::Circle(1.5)) == "Circle(1.5)");
    let rect = Shape::Rect { width: 2, height: 3 };
    assert!(format!("{:?}", rect) == "Rect { width: 2, height: 3 }");
    let generic = Generic { value: Some(Unit) };
    assert!(format!("{:?}", generic) == "Generic { value: Some(Unit) }");
}

#[cfg_attr(test, test)]
pub fn test_builtin() {
    let text = "tab\t\"quote\" \\ new\nline";
    assert!(format!("{:?}", text) == r#""tab\t\"quote\" \\ new\nline""#);
    assert!(format!("{:?}", 'a') == "'a'");
    assert!(format!("{:?}", '\'') == r"'\''");
    assert!(format!("{:?}", 1.0f64) == "1.0");
    assert!(format!("{:?}", 0.25f64) == "0.25");
    let none: Option<u8> = None;
    assert!(format!("{:?}", none) == "None");
    assert!(format!("{:?}", Some("s")) == r#"Some("s")"#);
    let pairs: Vec<(&str, u16)> = vec![("a", 1), ("b", 2)];
    assert!(format!("{:?}", pairs) == r#"[("a", 1), ("b", 2)]"#);
    let empty: Vec<u8> = vec![];
    assert!(format!("{:?}", empty) == "[]");
}

#[cfg_attr(test, test)]
pub fn test_collections() {
    let mut map = HashMap::new();
    map.insert("key", vec![1u8]);
    assert!(format!("{:?}", map) == r#"{"key": [1]}"#);
    let mut set = HashSet::new();
    set.insert(7u64);
    assert!(format!("{:?}", set) == "{7}");
    let path = PathBuf::from("dir/file.txt");
    assert!(format!("{:?}", path) == r#""dir/file.txt""#);
}
