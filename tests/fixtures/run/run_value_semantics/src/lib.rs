//! Behavior of value types and classes in the C# output.
//! Every `pub fn test_*` is run by `cargo test` (tests/run.rs) and, transpiled, by
//! dotnet/r2CsFixture.Tests; a failed assert! panics in both.

#[cfg_attr(test, test)]
pub fn test_swap_locals() {
    let mut a = 1;
    let mut b = 2;
    core::mem::swap(&mut a, &mut b);
    assert!(a == 2 && b == 1, "swapped");
}

#[cfg_attr(test, test)]
pub fn test_local_value_writes() {
    let mut n = 0u32;
    n += 1;
    let mut t = (1u32, 2u32);
    t.0 = 3;
    assert!(n == 1, "n");
    assert!(t.0 == 3 && t.1 == 2, "tuple");
}

pub struct Holder {
    pub items: Vec<u32>,
    pub count: u32,
}

fn fill(h: &mut Holder) {
    h.count += 1;
    h.items.push(h.count);
}

#[cfg_attr(test, test)]
pub fn test_class_through_mut_ref() {
    let mut h = Holder { items: Vec::new(), count: 0 };
    fill(&mut h);
    fill(&mut h);
    assert!(h.count == 2, "count");
    assert!(h.items.len() == 2 && h.items[1] == 2, "items");
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    A,
    B,
}

#[cfg_attr(test, test)]
pub fn test_copy_enum_rebinding() {
    let a = Kind::A;
    let mut b = a;
    b = if b == Kind::A { Kind::B } else { Kind::A };
    assert!(a == Kind::A, "original is kept");
    assert!(b == Kind::B, "rebound");
}

// `*r = v` through `&mut Vec` replaces the contents of the C# object that the reference is

fn replace_vec(target: &mut Vec<i32>, value: Vec<i32>) {
    *target = value;
}

#[cfg_attr(test, test)]
pub fn test_assign_through_mut_ref() {
    let mut v = vec![1];
    replace_vec(&mut v, vec![2, 3]);
    assert!(v == vec![2, 3]);
    v.push(4);
    assert!(v.len() == 3);
}

// `String` is the immutable `string` of C#: the methods that change it assign to the variable or
// the field

struct Message {
    text: String,
    pair: (String, u32),
}

impl Message {
    fn add(&mut self, part: &str) {
        self.text.push_str(part);
        self.text.push('\u{1F600}');
        self.pair.0 += part;
    }
}

#[cfg_attr(test, test)]
pub fn test_string_changes() {
    use std::fmt::Write;
    let mut text = String::new();
    let before = text.clone();
    text.push('a');
    text.push_str("bc");
    text += "d";
    String::push_str(&mut text, &String::from("e"));
    write!(text, "{}-{:?}", 1, "x").unwrap();
    assert!(text == "abcde1-\"x\"");
    assert!(before.is_empty());
    let copy = text.clone();
    text.clear();
    assert!(text.is_empty() && copy == "abcde1-\"x\"");

    let mut message = Message { text: String::from("m"), pair: (String::from("p"), 1) };
    message.add("x");
    message.text.push('!');
    assert!(message.text == "mx\u{1F600}!");
    assert!(message.pair.0 == "px" && message.pair.1 == 1);
    // the places of `mem::take` and `replace`
    let taken = std::mem::take(&mut message.text);
    assert!(taken == "mx\u{1F600}!" && message.text.is_empty());
    let old = std::mem::replace(&mut message.pair.0, String::from("new"));
    assert!(old == "px" && message.pair.0 == "new");

    let mut each = String::new();
    for (i, c) in ["x", "y"].iter().enumerate() {
        if i != 0 {
            each.push(',');
        }
        each.push_str(c);
    }
    assert!(each == "x,y");
    let mut add = |part: &str| each.push_str(part);
    add("1");
    add("2");
    assert!(each == "x,y12");
}
