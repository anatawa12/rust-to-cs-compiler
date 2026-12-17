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

#[cfg_attr(test, test)]
pub fn test_non_ascii_chars() {
    // 1, 2, 3 and 4 bytes in UTF-8
    let text = "a\u{e9}\u{65e5}\u{1d11e}";
    let mut chars = text.chars();
    assert!(chars.next() == Some('a'));
    assert!(chars.next() == Some('\u{e9}'));
    assert!(chars.next() == Some('\u{65e5}'));
    assert!(chars.next() == Some('\u{1d11e}'));
    assert!(chars.next().is_none());

    let mut built = String::new();
    built.push('a');
    built.push('\u{e9}');
    built.push('\u{65e5}');
    built.push('\u{1d11e}');
    assert!(built == text);
    assert!(built.len() == 10);
    assert!(text.contains('\u{1d11e}'));
    assert!(!text.contains('b'));
}

#[cfg_attr(test, test)]
pub fn test_str_ops() {
    let mut parts = "a,\u{3042},,b".split(',');
    assert!(parts.next() == Some("a"));
    assert!(parts.next() == Some("\u{3042}"));
    assert!(parts.next() == Some(""));
    assert!(parts.next() == Some("b"));
    assert!(parts.next().is_none());

    let mut parts = "a::b::c".split("::");
    assert!(parts.next() == Some("a"));
    assert!(parts.next() == Some("b"));
    assert!(parts.next() == Some("c"));
    assert!(parts.next().is_none());

    assert!("key=value=x".split_once('=') == Some(("key", "value=x")));
    assert!("key: value".split_once(": ") == Some(("key", "value")));
    assert!("key".split_once('=').is_none());

    let mut lines = "a\nb\r\n\nc".lines();
    assert!(lines.next() == Some("a"));
    assert!(lines.next() == Some("b"));
    assert!(lines.next() == Some(""));
    assert!(lines.next() == Some("c"));
    assert!(lines.next().is_none());

    assert!("a\\b\\\u{3042}".replace('\\', "/") == "a/b/\u{3042}");
    assert!("abc" < "abd");
    assert!("ab" < "abc");
    assert!("b" > "abc");
    assert!("\u{3042}" > "z");
}
