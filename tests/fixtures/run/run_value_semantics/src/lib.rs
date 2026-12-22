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

// `*r = v` through `&mut String` and `&mut Vec` (as serde_core's in-place visitors) replaces the
// contents of the C# object that the reference is
fn replace_string(target: &mut String, value: String) {
    *target = value;
}

fn replace_vec(target: &mut Vec<i32>, value: Vec<i32>) {
    *target = value;
}

#[cfg_attr(test, test)]
pub fn test_assign_through_mut_ref() {
    let mut s = String::from("old");
    replace_string(&mut s, String::from("new"));
    assert!(s == "new");
    s.push('!');
    assert!(s == "new!");
    let mut v = vec![1];
    replace_vec(&mut v, vec![2, 3]);
    assert!(v == vec![2, 3]);
    v.push(4);
    assert!(v.len() == 3);
}
