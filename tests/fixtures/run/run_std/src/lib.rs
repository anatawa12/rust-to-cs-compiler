//! Standard library behaviors that the install flow of vrc-get-vpm relies on.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

const PATTERN: &[u8] = br##""a-b""##;

#[cfg_attr(test, test)]
pub fn test_byte_string() {
    assert!(PATTERN.len() == 5);
    assert!(PATTERN[0] == b'"');
}

#[cfg_attr(test, test)]
pub fn test_split_at_chars() {
    let text = "m_EditorVersion: 2022.3.22f1\r\nnext";
    assert!(text.split_once(['\r', '\n']) == Some(("m_EditorVersion: 2022.3.22f1", "\nnext")));
    assert!(text.split_once(['\n', '\r']) == Some(("m_EditorVersion: 2022.3.22f1", "\nnext")));
    assert!("abc".split_once(['x', 'y']).is_none());
    assert!("a\u{3042}b".split_once(['b', '\u{3042}']) == Some(("a", "b")));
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
    // the same components; with `r2cs_default_keys`, the paths are compared as strings
    if !cfg!(r2cs_default_keys) {
        assert!(map.get(Path::new("Repos//b.json")) == Some(&2));
    }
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
    assert!(built.as_bytes().len() == 10);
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

// `AsRef` arguments: `impl AsRef<Path>`, the blanket impl for `&T`, and `AsRef<str>` / `AsRef<[u8]>`
fn path_len(path: impl AsRef<Path>) -> usize {
    path.as_ref().as_os_str().as_encoded_bytes().len()
}

fn total_len<S: AsRef<str>>(items: &[S]) -> usize {
    items.iter().map(|s| s.as_ref().as_bytes().len()).sum()
}

fn first_byte(bytes: impl AsRef<[u8]>) -> u8 {
    bytes.as_ref()[0]
}

#[cfg_attr(test, test)]
pub fn test_split_patterns() {
    // any of the chars
    fn parts(s: &str) -> Vec<&str> {
        s.split(['\r', '\n', 'é']).collect()
    }
    assert!(parts("a\r\nbcéd") == vec!["a", "", "bc", "d"]);
    assert!(parts("") == vec![""]);
    assert!(parts("a\n") == vec!["a", ""]);
    const TYPES: [char; 3] = ['a', 'f', 'é'];
    assert!("f1".strip_prefix(TYPES) == Some("1"));
    assert!("éf".strip_prefix(TYPES) == Some("f"));
    assert!("1f".strip_prefix(TYPES).is_none());
    assert!("".strip_prefix(TYPES).is_none());
}

#[cfg_attr(test, test)]
pub fn test_as_ref() {
    let owned = PathBuf::from("a/b");
    assert!(path_len("abc") == 3);
    assert!(path_len(String::from("abcd")) == 4);
    assert!(path_len(&owned) == 3);
    assert!(path_len(owned.join("c")) == 5);
    assert!(owned.join(Path::new("d")).starts_with("a"));
    assert!(PathBuf::from(&String::from("x/y")) == Path::new("x").join("y"));
    assert!(total_len(&["ab", "c"]) == 3);
    assert!(total_len(&[String::from("abc")]) == 3);
    assert!(first_byte("A") == b'A');
    assert!(first_byte(vec![7u8]) == 7);
    let mut buf = PathBuf::from("dir");
    buf.push("file");
    buf.set_extension("txt");
    assert!(buf.to_str() == Some("dir/file.txt"));
}

// `ToOwned` and `fmt::Write` through bounds
fn owned_of<T: ToOwned + ?Sized>(value: &T) -> T::Owned {
    value.to_owned()
}

struct Text {
    text: String,
}

impl std::fmt::Write for Text {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.text.push_str(s);
        Ok(())
    }
}

fn write_twice<W: std::fmt::Write>(out: &mut W, text: &str) -> std::fmt::Result {
    out.write_str(text)?;
    out.write_char('-')?;
    write!(out, "{text}")
}

#[cfg_attr(test, test)]
pub fn test_to_owned_and_write() {
    let s: String = owned_of("abc");
    assert!(s == "abc");
    let bytes = vec![1u8, 2];
    let v: Vec<u8> = owned_of(bytes.as_slice());
    assert!(v.len() == 2);
    let p: PathBuf = owned_of(Path::new("a/b"));
    assert!(p == Path::new("a/b"));
    let n: u32 = owned_of(&5u32);
    assert!(n == 5);
    let mut out = Text { text: String::new() };
    write_twice(&mut out, "x").unwrap();
    assert!(out.text == "x-x");
}

// `a[i]`: the built-in indexing of slices / `Vec` / `str`, and `Index` impls through witnesses
struct Grid {
    width: usize,
    cells: Vec<u32>,
}

impl std::ops::Index<(usize, usize)> for Grid {
    type Output = u32;

    fn index(&self, index: (usize, usize)) -> &u32 {
        &self.cells[index.1 * self.width + index.0]
    }
}

// the indexing of `Vec` is built in, without a witness to pass to such a bound
fn origin_of<C: std::ops::Index<(usize, usize), Output = u32>>(items: &C) -> u32 {
    items[(0, 0)]
}

#[cfg_attr(test, test)]
pub fn test_index() {
    let mut map = HashMap::new();
    map.insert(String::from("a"), 1);
    assert!(map["a"] == 1);
    let grid = Grid { width: 2, cells: vec![1, 2, 3, 4] };
    assert!(grid[(1, 1)] == 4);
    let values = vec![9u32, 8];
    assert!(values[1] == 8);
    assert!(origin_of(&grid) == 1);
    assert!(&"hello"[..] == "hello");
}

pub struct Meters {
    value: String,
}

impl std::ops::Deref for Meters {
    type Target = String;
    fn deref(&self) -> &String {
        &self.value
    }
}

fn target_len<D: std::ops::Deref<Target = String>>(d: &D) -> usize {
    d.as_bytes().len()
}

#[cfg_attr(test, test)]
pub fn test_deref() {
    let meters = Meters { value: String::from("12m") };
    // autoderef: `Meters` to `String` to `str`
    assert!(meters.as_bytes().len() == 3);
    assert!(meters.starts_with("12"));
    let s: &str = &meters;
    assert!(s == "12m");
    assert!(target_len(&meters) == 3);
    let boxed: Option<Box<str>> = Some("x".into());
    assert!(boxed.as_deref() == Some("x"));
    let owned: Option<String> = None;
    assert!(owned.as_deref().is_none());
}

pub struct Names {
    names: Vec<Vec<char>>,
}

impl std::ops::Index<usize> for Names {
    type Output = Vec<char>;
    fn index(&self, index: usize) -> &Vec<char> {
        &self.names[index]
    }
}

impl std::ops::IndexMut<usize> for Names {
    fn index_mut(&mut self, index: usize) -> &mut Vec<char> {
        &mut self.names[index]
    }
}

fn append_first<C: std::ops::IndexMut<usize, Output = Vec<char>>>(c: &mut C) {
    c[0].push('!');
}

pub struct Stack {
    items: Vec<u32>,
}

impl std::ops::Deref for Stack {
    type Target = Vec<u32>;
    fn deref(&self) -> &Vec<u32> {
        &self.items
    }
}

impl std::ops::DerefMut for Stack {
    fn deref_mut(&mut self) -> &mut Vec<u32> {
        &mut self.items
    }
}

fn push_through<D: std::ops::DerefMut<Target = Vec<u32>>>(d: &mut D) {
    d.push(5);
}

#[cfg_attr(test, test)]
pub fn test_index_mut_and_deref_mut() {
    let mut names = Names { names: vec![vec!['a'], vec!['b']] };
    names[1].push('c');
    assert!(names[1] == vec!['b', 'c']);
    append_first(&mut names);
    assert!(names[0] == vec!['a', '!']);
    let mut stack = Stack { items: Vec::new() };
    stack.push(1);
    push_through(&mut stack);
    assert!(stack.len() == 2);
    assert!(stack[1] == 5);
}

/// Inherent and trait impls on concrete arguments of a generic struct: their methods with
/// `self` are extension methods of `s_Pair<int, …>` (`is_concrete_self_impl`).
pub struct Pair<A, B> {
    a: A,
    b: B,
}

impl Pair<i32, String> {
    pub fn new(a: i32, b: &str) -> Self {
        Pair {
            a,
            b: b.to_string(),
        }
    }

    pub fn describe(&self) -> String {
        format!("{}:{}", self.a, self.b)
    }

    pub fn set_a(&mut self, a: i32) {
        self.a = a;
    }
}

impl Pair<u8, u8> {
    pub fn describe(&self) -> String {
        format!("{}+{}", self.a, self.b)
    }
}

impl IntoIterator for Pair<i32, i32> {
    type Item = i32;
    type IntoIter = std::vec::IntoIter<i32>;
    fn into_iter(self) -> Self::IntoIter {
        vec![self.a, self.b].into_iter()
    }
}

#[cfg_attr(test, test)]
pub fn test_concrete_self_impl() {
    let mut named = Pair::new(1, "x");
    named.set_a(2);
    assert!(named.describe() == "2:x", "inherent impl on Pair<i32, String>");
    let bytes = Pair { a: 3u8, b: 4u8 };
    assert!(bytes.describe() == "3+4", "same name on Pair<u8, u8>");
    let mut sum = 0;
    for x in (Pair { a: 5, b: 6 }) {
        sum += x;
    }
    assert!(sum == 11, "IntoIterator on Pair<i32, i32>");
}

fn record(log: &mut Vec<u32>, value: u32) {
    log.push(value);
}

/// `return f();` of a function returning `()` in a match arm.
fn record_kind(log: &mut Vec<u32>, c: char) {
    match c {
        'a'..='z' => return record(log, 1),
        _ => record(log, 2),
    }
}

/// A binding of a range pattern (`c @ 'a'..='z'`).
fn letter_index(c: char) -> Option<u32> {
    match c {
        c @ 'a'..='z' => Some(c as u32 - 'a' as u32),
        _ => None,
    }
}

#[cfg_attr(test, test)]
pub fn test_emitter_patterns() {
    let mut log = Vec::new();
    record_kind(&mut log, 'q');
    record_kind(&mut log, '!');
    assert!(log == vec![1, 2], "unit return in a match arm");
    assert!(letter_index('c') == Some(2), "binding of a range pattern");
    assert!(letter_index('#').is_none(), "range pattern does not match");
    assert!(98u8 as char == 'b', "u8 as char");

    let mut zeros = [0u8; 4];
    zeros[2] = 7;
    assert!(zeros.len() == 4, "array repeat length");
    assert!(zeros[2] == 7 && zeros[0] == 0, "assignment through an array index");

    // a byte literal is a `byte` where C# takes the type from it
    let quote = if log.len() == 2 { b'"' } else { b'\\' };
    let bytes = [b'\\', quote];
    assert!(bytes[1] == 34, "byte literal in a conditional");

    // a generic function as a value: C# cannot infer the type arguments of the method group
    let pairs = Some(3).map(with_unit::<i32, u8>);
    assert!(matches!(pairs, Some((3, None))), "generic function as a value");

    let mut buf = [0u8; 4];
    assert!('a'.encode_utf8(&mut buf) == "a", "encode_utf8");
}

pub enum Shape {
    Dot,
    Line,
    #[cfg(any())]
    Never,
}

// a match statement (not an expression) with an arm of a variant that cfg removes
fn shape_len(shape: &Shape) -> u32 {
    let len;
    match shape {
        Shape::Dot => len = 0,
        Shape::Line => len = 1,
        #[cfg(any())]
        Shape::Never => len = 2,
    }
    len
}

// expanded without `r2cs_inline`, as all declarative macros without a lowering of their own
macro_rules! double {
    ($e:expr) => {
        $e * 2
    };
}

macro_rules! dot_pat {
    () => {
        Shape::Dot
    };
}

#[cfg_attr(test, test)]
pub fn test_declarative_macros() {
    assert!(double!(3 + 1) == 8, "an expression macro");
    let is_dot = match Shape::Dot {
        dot_pat!() => true,
        _ => false,
    };
    assert!(is_dot, "a pattern macro");
}

#[cfg_attr(test, test)]
pub fn test_cfg_arm_and_stringify() {
    assert!(shape_len(&Shape::Line) == 1, "match statement with a cfg-removed arm");
    assert!(shape_len(&Shape::Dot) == 0, "match statement with a cfg-removed arm");
    assert!(stringify!(Shape) == "Shape", "stringify!");
}

fn with_unit<T, U>(value: T) -> (T, Option<U>) {
    (value, None)
}

// the value of the loop is returned: its `break`s with a value are `return`s
fn first_over(values: &[u32], limit: u32) -> Option<u32> {
    let mut i = 0;
    loop {
        if i == values.len() {
            break None;
        }
        let value = values[i];
        i += 1;
        break match value {
            v if v > limit => Some(v),
            _ => continue,
        };
    }
}

// expanded with the cfg of the crate (one on the OS is reported: see ui_unsupported)
fn line_end() -> &'static str {
    cfg_select! {
        feature = "crlf" => { "\r\n" }
        _ => { "\n" }
    }
}

#[cfg_attr(test, test)]
pub fn test_loop_value_and_cfg_select() {
    assert!(first_over(&[1, 5, 3, 9], 4) == Some(5));
    assert!(first_over(&[1, 2], 4).is_none());
    assert!(line_end() == "\n");
}

// `cfg!` on the OS is checked at run time; the other atoms are those of the crate
#[cfg_attr(test, test)]
pub fn test_cfg_macro() {
    let eol = if cfg!(windows) { "\r\n" } else { "\n" };
    assert!(eol.ends_with('\n'));
    assert!(cfg!(windows) != cfg!(unix));
    assert!(cfg!(any(windows, unix)));
    assert!(cfg!(all(unix, not(windows))) == cfg!(unix));
    assert!(cfg!(target_family = "windows") == cfg!(windows));
    assert!(!(cfg!(target_os = "macos") && cfg!(target_os = "linux")));
    if cfg!(any(target_os = "macos", target_os = "linux")) {
        assert!(cfg!(unix));
    }
    assert!(!cfg!(feature = "crlf"));
}

// `Path::display` and the Debug of paths and `OsStr` (written in Rust in exstd)
#[cfg_attr(test, test)]
pub fn test_path_display_and_debug() {
    let path = std::path::Path::new("dir/a \"b\".txt");
    assert!(path.display().to_string() == "dir/a \"b\".txt");
    assert!(format!("{}", path.display()) == "dir/a \"b\".txt");
    assert!(format!("{:?}", path) == r#""dir/a \"b\".txt""#);
    assert!(format!("{:?}", path.to_path_buf()) == r#""dir/a \"b\".txt""#);
    assert!(format!("{:?}", path.as_os_str()) == r#""dir/a \"b\".txt""#);
    assert!(format!("{:?}", path.as_os_str().to_os_string()) == r#""dir/a \"b\".txt""#);
}

// The components of a path, and what is computed from them (exstd reads them only from the start)
fn describe(path: &str) -> String {
    let mut out = String::new();
    for component in Path::new(path).components() {
        match component {
            Component::Prefix(_) => out.push_str("prefix "),
            Component::RootDir => out.push_str("root "),
            Component::CurDir => out.push_str("cur "),
            Component::ParentDir => out.push_str("parent "),
            Component::Normal(name) => {
                out.push_str(name.to_str().unwrap());
                out.push(' ');
            }
        }
    }
    out
}

fn text(path: Option<&Path>) -> &str {
    path.map_or("none", |x| x.to_str().unwrap())
}

fn with_ext(path: &str, extension: &str) -> String {
    let path = Path::new(path).with_extension(extension);
    path.to_str().unwrap().to_string()
}

#[cfg_attr(test, test)]
pub fn test_path_components() {
    assert!(describe("") == "");
    assert!(describe("a//b/./c/") == "a b c ");
    assert!(describe("./a/../b") == "cur a parent b ");
    assert!(describe("..") == "parent ");
    assert!(describe("/") == "root ");
    assert!(describe("//a/.") == "root a ");
    assert!(describe(".../.a") == "... .a ");

    assert!(text(Path::new("a/b/").parent()) == "a");
    assert!(text(Path::new("a//./b").parent()) == "a");
    assert!(text(Path::new("/a").parent()) == "/");
    assert!(text(Path::new("a").parent()) == "");
    assert!(text(Path::new("./a").parent()) == ".");
    assert!(text(Path::new("/").parent()) == "none");
    assert!(text(Path::new("").parent()) == "none");

    assert!(Path::new("a/b.c/").file_name() == Some("b.c".as_ref()));
    assert!(Path::new("a/..").file_name().is_none());
    assert!(Path::new("/").file_name().is_none());
    assert!(Path::new("a.tar.gz").extension() == Some("gz".as_ref()));
    assert!(Path::new("a.").extension() == Some("".as_ref()));
    assert!(Path::new(".a").extension().is_none());
    assert!(with_ext("a/b.zip", "zip.sha256") == "a/b.zip.sha256");
    assert!(with_ext("a/.b/", "c") == "a/.b.c");
    assert!(with_ext("a/b.c", "") == "a/b");
    assert!(with_ext("..", "c") == "..");
}

#[cfg_attr(test, test)]
pub fn test_path_prefix_and_eq() {
    assert!(Path::new("a/b") == Path::new("a//b/./"));
    assert!(Path::new("a/b") != Path::new("/a/b"));
    assert!(Path::new("a/b") != Path::new("a"));
    assert!(Path::new("a") != Path::new("a/b"));
    assert!(Path::new("a/../b") != Path::new("b"));

    assert!(Path::new("Assets/a").starts_with("Assets"));
    assert!(!Path::new("Assets2/a").starts_with("Assets"));
    assert!(!Path::new("Assets").starts_with("Assets/a"));
    assert!(text(Path::new("/a/b/c").strip_prefix("/a").ok()) == "b/c");
    assert!(text(Path::new("a/b").strip_prefix("a/b/").ok()) == "");
    assert!(text(Path::new("a/b").strip_prefix("b").ok()) == "none");

    assert!(Path::new("/a").is_absolute());
    assert!(!Path::new("a").is_absolute());
    assert!(text(Some(&Path::new("a").join("/b"))) == "/b");
    assert!(text(Some(&Path::new("a/").join("b"))) == "a/b");
    assert!(text(Some(&Path::new("").join("b"))) == "b");
    assert!(text(Some(&Path::new("a").join(""))) == "a/");
    let mut path = PathBuf::from("a/b");
    assert!(path.pop() && path.pop());
    assert!(!path.pop());
    assert!(path.as_os_str().is_empty());
    assert!(Path::new("\u{3042}/b").to_string_lossy() == "\u{3042}/b");
}

// the methods of `str`, a C# `string`, with chars outside the BMP (2 UTF-16 units) and in UTF-8
#[cfg_attr(test, test)]
pub fn test_str_methods() {
    let smile = "a\u{1F600}b\u{3042}";
    assert!(smile.chars().collect::<Vec<_>>() == vec!['a', '\u{1F600}', 'b', '\u{3042}']);
    assert!(smile.chars().collect::<String>() == smile);
    assert!(smile.split_once('\u{1F600}') == Some(("a", "b\u{3042}")));
    assert!(smile.split_once(['\u{3042}', '\u{1F600}']) == Some(("a", "b\u{3042}")));
    assert!("\u{1F600}b".strip_prefix(['x', '\u{1F600}']) == Some("b"));
    assert!(smile.starts_with('a') && smile.ends_with('\u{3042}') && smile.contains('\u{1F600}'));
    assert!(smile.as_bytes() == b"a\xF0\x9F\x98\x80b\xE3\x81\x82");
    assert!(std::str::from_utf8(b"\xF0\x9F\x98\x80") == Ok("\u{1F600}"));
    assert!(std::str::from_utf8(b"a\xF0\x9F").is_err());
    assert!(String::from_utf8(smile.as_bytes().to_vec()).unwrap() == smile);
    assert!(" \u{3000}\u{A0}x y\u{2003}\n".trim() == "x y");
    assert!("a\n\nb\r\n".lines().collect::<Vec<_>>() == vec!["a", "", "b"]);
    assert!("a\r\nb\r".lines().collect::<Vec<_>>() == vec!["a", "b\r"]);
    assert!("".lines().next().is_none());
    assert!("a,,b,".split(',').collect::<Vec<_>>() == vec!["a", "", "b", ""]);
    assert!("a::b".split("::").collect::<Vec<_>>() == vec!["a", "b"]);
    assert!("b" > "a" && "a" < "ab" && "Z" < "a" && String::from("a") <= String::from("a"));
    assert!(matches!("\u{1F600}\"", "\u{1F600}\""));
}

struct Location {
    path: PathBuf,
    name: std::ffi::OsString,
}

// `PathBuf` and `OsString` are the C# `string`: the methods with `&mut self` write the place back
#[cfg_attr(test, test)]
pub fn test_path_changes() {
    let mut path = PathBuf::new();
    path.push("a");
    path.push(Path::new("b.txt"));
    let before = path.clone();
    assert!(path.set_extension("zip"));
    assert!(text(Some(&path)) == Path::new("a").join("b.zip").to_str().unwrap());
    assert!(before == Path::new("a/b.txt"));
    assert!(path.set_extension(""));
    assert!(path == Path::new("a/b"));
    let mut count = 0;
    while path.pop() {
        count += 1;
    }
    assert!(count == 2);
    assert!(path.as_os_str().is_empty());
    assert!(!path.set_extension("a"));

    let mut location = Location { path: "dir".into(), name: std::ffi::OsString::new() };
    location.path.push("file");
    location.name.push("x");
    location.name.push(location.path.file_name().unwrap());
    assert!(location.path.to_string_lossy() == Path::new("dir").join("file").to_string_lossy());
    assert!(location.name == *"xfile");
    assert!(location.name.into_string() == Ok("xfile".to_string()));
    if location.path.pop() {
        location.path.push("other");
    }
    assert!(location.path == Path::new("dir/other"));

    let taken = std::mem::take(&mut location.path);
    assert!(taken == Path::new("dir/other"));
    assert!(location.path == PathBuf::new());
    assert!(format!("{}", Path::new("a").display()) == "a");
}

// outside ASCII: the offsets in the path are those of UTF-16 in C#
#[cfg_attr(test, test)]
pub fn test_path_non_ascii() {
    let path = Path::new("日本/𠮟る.テスト.zip");
    assert!(path.file_name() == Some("𠮟る.テスト.zip".as_ref()));
    assert!(path.file_stem() == Some("𠮟る.テスト".as_ref()));
    assert!(path.extension() == Some("zip".as_ref()));
    assert!(text(path.parent()) == "日本");
    assert!(path.starts_with("日本"));
    assert!(text(path.strip_prefix("日本").ok()) == "𠮟る.テスト.zip");
    assert!(path.with_extension("é") == Path::new("日本/𠮟る.テスト.é"));
}

// the keys are compared by the components of the paths (not with `r2cs_default_keys`)
#[cfg_attr(test, test)]
pub fn test_hash_map_path_keys() {
    if cfg!(r2cs_default_keys) {
        return;
    }
    let mut map = std::collections::HashMap::<PathBuf, Vec<i32>>::new();
    assert!(map.get(Path::new("a")).is_none());
    assert!(map.remove(Path::new("a")).is_none());
    map.insert(PathBuf::from("a/b"), vec![1]);
    assert!(map.insert(PathBuf::from("a//b/"), vec![2]) == Some(vec![1]));
    map.entry(PathBuf::from("a/./b")).or_default().push(5);
    map.entry(PathBuf::from("c")).or_default().push(3);
    assert!(map.len() == 2);
    assert!(map.get(Path::new("a/b/")) == Some(&vec![2, 5]));
    for value in map.values_mut() {
        value.push(9);
    }
    assert!(map.remove(Path::new("a//b")) == Some(vec![2, 5, 9]));
    assert!(!map.contains_key(Path::new("a/b")));
    assert!(map.contains_key(Path::new("c/")));
    let mut other = map.clone();
    other.insert(PathBuf::from("d"), vec![4]);
    assert!(map.len() == 1 && other.len() == 2);
    map.clear();
    assert!(!map.contains_key(Path::new("c")) && other.contains_key(Path::new("c")));
}

#[cfg_attr(test, test)]
pub fn test_vec_deque() {
    let mut queue: std::collections::VecDeque<i32> = [2, 3].into_iter().collect();
    queue.push_front(1);
    queue.push_back(4);
    queue.extend([5, 6]);
    assert!(queue.len() == 6 && queue.front() == Some(&1) && queue.back() == Some(&6));
    assert!(queue.pop_front() == Some(1));
    assert!(queue.pop_back() == Some(6));
    queue.retain(|x| x % 2 == 1);
    let mut iter = queue.iter();
    assert!(iter.len() == 2 && iter.next_back() == Some(&5) && iter.next() == Some(&3));
    assert!(queue.into_iter().collect::<Vec<_>>() == [3, 5]);
    let mut empty = std::collections::VecDeque::<String>::new();
    assert!(empty.pop_front().is_none() && empty.pop_back().is_none() && empty.is_empty());
}

// `.ok()?` of a function that throws returns `None`, also inside `Some(..)`
#[cfg_attr(test, test)]
pub fn test_ok_try() {
    use std::str::FromStr;
    fn pair(a: &str, b: &str) -> Option<(u8, Option<u16>)> {
        let first = a.parse::<u8>().ok()?;
        let second = Some(b.parse::<u16>().ok()?);
        Some((first, second))
    }
    assert!(pair("1", "2") == Some((1, Some(2))));
    assert!(pair("x", "2").is_none());
    assert!(pair("1", "x").is_none());
    let closure = |a: &str| -> Option<u8> { Some(a.parse().ok()?) };
    assert!(closure("3") == Some(3) && closure("") == None);
    // unsigned integers are parsed without an exception
    assert!(u8::from_str("+7").ok() == Some(7));
    assert!("256".parse::<u8>().ok().is_none() && "-0".parse::<u32>().ok().is_none());
    assert!("18446744073709551615".parse::<u64>().ok() == Some(u64::MAX));
}

#[cfg_attr(r2cs, r2cs_try_pattern)]
fn try_pattern_digit(s: &str) -> Option<u8> {
    if s == "one" {
        return Some(1);
    }
    let n = s.parse::<u8>().ok()?;
    if n > 9 {
        return None;
    }
    Some(n)
}

fn try_pattern_let_else(s: &str) -> u8 {
    let Some(n) = try_pattern_digit(s) else {
        return 100;
    };
    n
}

#[cfg_attr(test, test)]
pub fn test_try_pattern() {
    assert!(try_pattern_let_else("3") == 3);
    assert!(try_pattern_let_else("one") == 1);
    assert!(try_pattern_let_else("10") == 100);
    let mut sum = 0;
    if let Some(n) = try_pattern_digit("4") {
        sum += n;
    }
    if let Some(n) = try_pattern_digit("x") {
        sum += n;
    }
    assert!(sum == 4);
    assert!(try_pattern_digit("5").map(|x| x + 1) == Some(6));
}

struct Letter(u8);
struct NotLetter;

impl TryFrom<u8> for Letter {
    type Error = NotLetter;

    #[cfg_attr(r2cs, r2cs_ok_variant)]
    fn try_from(value: u8) -> Result<Self, NotLetter> {
        match value {
            b'a' => Ok(Letter(1)),
            _ => Err(NotLetter),
        }
    }
}

#[cfg_attr(test, test)]
pub fn test_ok_variant() {
    assert!(Letter::try_from(b'a').ok().map(|x| x.0) == Some(1));
    assert!(Letter::try_from(b'z').ok().is_none());
    assert!(Letter::try_from(b'z').is_err());
    let parse = |s: &str| s.parse::<std::num::NonZeroU8>().ok().map(|x| x.get());
    assert!(parse("3") == Some(3));
    assert!(parse("0").is_none());
    assert!(parse("256").is_none());
}

#[cfg_attr(test, test)]
pub fn test_char_literal_pattern() {
    let s = "a.b\\c\"d";
    assert!(s.contains('.') && s.contains('\\') && s.contains('"') && !s.contains('x'));
    assert!(s.starts_with('a') && s.ends_with('d'));
    assert!(s.split_once('\\') == Some(("a.b", "c\"d")));
    assert!(s.split('.').count() == 2);
}
