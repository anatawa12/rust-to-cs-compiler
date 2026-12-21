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

// Display, to_string and a `Box<dyn Error>` with a source
#[derive(Debug)]
struct InnerError;

impl std::fmt::Display for InnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("inner")
    }
}

impl std::error::Error for InnerError {}

#[derive(Debug)]
struct OuterError(InnerError);

impl std::fmt::Display for OuterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "outer {}", 1)
    }
}

impl std::error::Error for OuterError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

fn show_all<T: std::fmt::Display>(items: &[T]) -> String {
    let mut out = String::new();
    for item in items {
        out.push_str(&item.to_string());
        out.push_str(&format!("[{item}]"));
    }
    out
}

#[cfg_attr(test, test)]
pub fn test_display_and_error() {
    let boxed: Box<dyn std::error::Error> = Box::new(OuterError(InnerError));
    assert!(boxed.to_string() == "outer 1");
    assert!(boxed.source().unwrap().to_string() == "inner");
    assert!(format!("{:?}", boxed) == "OuterError(InnerError)");
    assert!(show_all(&[1u32, 20]) == "1[1]20[20]");
    assert!(format!("{} {} {}", 1.5f64, true, 'c') == "1.5 true c");
    assert!(format!("{}", -3i64) == "-3");
}
