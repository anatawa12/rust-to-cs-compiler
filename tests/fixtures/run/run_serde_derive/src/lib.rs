//! The expansions of serde_derive, transpiled as they are, with the real serde (the facade) and
//! serde_json (exserde_json in C#).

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
