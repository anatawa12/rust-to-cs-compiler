//! Standard library behaviors that the install flow of vrc-get-vpm relies on.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

const PATTERN: &[u8] = br##""a-b""##;

#[cfg_attr(test, test)]
pub fn test_byte_string() {
    assert!(PATTERN.len() == 5);
    assert!(PATTERN[0] == b'"');
    let buffer = b"x: \"a-b\"\n";
    assert!(buffer.windows(PATTERN.len()).any(|s| s == PATTERN));
    assert!(!b"x: a-b".windows(PATTERN.len()).any(|s| s == PATTERN));
}

#[cfg_attr(test, test)]
pub fn test_find_chars() {
    let text = "m_EditorVersion: 2022.3.22f1\r\nnext";
    assert!(text.find(['\r', '\n']) == Some(28));
    assert!(text.find(['\n', '\r']) == Some(28));
    assert!("abc".find(['x', 'y']).is_none());
    assert!("a\u{3042}b".find(['b', '\u{3042}']) == Some(1));
}

#[derive(Default)]
struct WithDefaultStr {
    name: Box<str>,
    text: String,
}

#[cfg_attr(test, test)]
pub fn test_default_str() {
    let value = WithDefaultStr::default();
    assert!(value.name.is_empty());
    assert!(value.name.to_string() == "");
    assert!(&*value.name == "");
    assert!(value.text.is_empty());
    assert!(format!("[{}]", value.name) == "[]");
}

#[cfg_attr(test, test)]
pub fn test_path_key() {
    let mut map = HashMap::<Box<Path>, i32>::new();
    map.insert(Path::new("Repos/a.json").into(), 1);
    map.insert(PathBuf::from("Repos/b.json").into_boxed_path(), 2);
    assert!(map.get(Path::new("Repos/a.json")) == Some(&1));
    // the same components
    assert!(map.get(Path::new("Repos//b.json")) == Some(&2));
    assert!(map.get(Path::new("Repos/c.json")).is_none());
    map.insert(Path::new("Repos/a.json").into(), 3);
    assert!(map.len() == 2);
    assert!(map.get(Path::new("Repos/a.json")) == Some(&3));
}
