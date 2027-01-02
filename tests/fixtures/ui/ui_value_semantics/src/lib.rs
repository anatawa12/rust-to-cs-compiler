//! Writes C# value semantics cannot keep (src/codegen/body/emitter/value_semantics.rs).
//! Each `//~ ERROR` annotation names the error the transpiler reports on that line.

#[derive(Clone, Copy)]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy)]
pub enum Kind {
    A,
    B,
}

// A: `&mut` to a C# value type is a copy of the value

pub fn add_assign_through_ref(v: &mut u32) {
    *v += 1; //~ ERROR r2cs_unsupported_write_through_value_type_ref
}

pub fn tuple_field_through_ref(t: &mut (u32, u32)) {
    t.0 = 1; //~ ERROR r2cs_unsupported_write_through_value_type_ref
}

pub fn mut_ref_to_local() -> u32 {
    let mut n = 0;
    add_assign_through_ref(&mut n); //~ ERROR r2cs_unsupported_mut_ref_to_value_type
    n
}

pub fn ref_mut_binding(o: &mut Option<u32>) {
    if let Some(x) = o { //~ ERROR r2cs_unsupported_ref_mut_binding_to_value_type
        *x += 1; //~ ERROR r2cs_unsupported_write_through_value_type_ref
    }
}

// B: a Copy struct / enum is a C# class shared by its copies

pub fn field_of_copy_struct(p: &mut Point) {
    p.x = 1; //~ ERROR r2cs_unsupported_write_into_shared_copy
}

pub fn field_of_copied_local() -> u32 {
    let a = Point { x: 0, y: 0 };
    let mut b = a;
    b.x = 1; //~ ERROR r2cs_unsupported_write_into_shared_copy
    a.x + b.y
}

pub fn replace_copy_enum(s: &mut Shape) {
    *s = Shape::Empty; //~ ERROR r2cs_unsupported_write_into_shared_copy
}

// an enum without fields is a C# `enum`, a value type

pub fn replace_cs_enum(k: &mut Kind) {
    *k = Kind::B; //~ ERROR r2cs_unsupported_assignment_through_reference
}

pub fn borrow_cs_enum(mut k: Kind) {
    replace_cs_enum(&mut k); //~ ERROR r2cs_unsupported_mut_ref_to_value_type
}

#[derive(Clone, Copy)]
pub enum Shape {
    Empty,
    Line(u32),
}

// fine

pub fn swap_locals() -> u32 {
    let mut a = 1;
    let mut b = 2;
    core::mem::swap(&mut a, &mut b);
    a
}

pub fn local_writes() -> u32 {
    let mut n = 0;
    n += 1;
    let mut t = (1, 2);
    t.0 = 3;
    n + t.0
}

pub struct Holder {
    pub items: Vec<u32>,
    pub count: u32,
}

pub fn class_fields(h: &mut Holder) {
    h.count = 1;
    h.items.push(1);
}

pub fn kind_is_a(k: Kind) -> bool {
    matches!(k, Kind::A)
}

// `String` is the immutable `string` of C#: a `&mut String` is a copy of the value

pub struct Named {
    name: String,
}

pub fn append(s: &mut String) {
    s.push('a'); //~ ERROR r2cs_unsupported_write_through_value_type_ref
    s.push_str("b"); //~ ERROR r2cs_unsupported_write_through_value_type_ref
    *s = String::new(); //~ ERROR r2cs_unsupported_assignment_through_reference
}

pub fn string_references(mut named: Named, mut names: Vec<String>) {
    append(&mut named.name); //~ ERROR r2cs_unsupported_mut_ref_to_value_type
    names[0].push('a'); //~ ERROR r2cs_unsupported_write_through_value_type_ref
    for name in &mut names {
        name.push('a'); //~ ERROR r2cs_unsupported_write_through_value_type_ref
    }
    named.name.push('a');
}

// `PathBuf` and `OsString` are also `string`
pub fn append_path(path: &mut std::path::PathBuf) {
    path.push("a"); //~ ERROR r2cs_unsupported_write_through_value_type_ref
}

pub fn path_references(mut path: std::path::PathBuf, mut names: Vec<std::ffi::OsString>) {
    append_path(&mut path); //~ ERROR r2cs_unsupported_mut_ref_to_value_type
    names[0].push("a"); //~ ERROR r2cs_unsupported_write_through_value_type_ref
    path.push("a");
    path.pop();
}

// B: a value of an `r2cs_immutable` type is shared by its clones

#[cfg_attr(r2cs, r2cs_immutable)]
#[derive(Clone)]
pub struct Frozen {
    pub number: u32,
    pub name: String,
    pub nickname: Option<String>,
}

#[cfg_attr(r2cs, r2cs_immutable)]
#[derive(Clone)]
pub enum FrozenKind {
    Number(u32),
    Frozen(Frozen),
}

#[cfg_attr(r2cs, r2cs_immutable)]
pub struct NotFrozen {
    pub cell: Option<std::cell::Cell<u32>>, //~ ERROR r2cs_unsupported_immutable_field
}

#[cfg_attr(r2cs, r2cs_immutable)]
#[derive(Clone, PartialEq)]
pub struct Items {
    pub items: Vec<String>,
    pub name: Option<u32>,
}

fn take_vec(_: Vec<String>) {}

pub fn reads(value: &Items, other: Items) -> usize {
    let n = value.items.len();
    let first: &String = &value.items[0];
    let copy = value.items.clone();
    take_vec(copy);
    for item in &other.items {
        let _ = (item, first, other.items == value.items);
    }
    match other.name {
        Some(_) => {}
        None => {}
    }
    let Items { items, .. } = value;
    match &other.items[..] {
        [] => {}
        _ => {}
    }
    let _ = format!("{:?}", other.items);
    n + items.len()
}

// values that cannot be changed are used by value
pub fn move_immutable(value: Frozen) -> (String, Items, String) {
    let owner = ItemsOwner { items: Items { items: Vec::new(), name: None }, text: String::new() };
    (value.name, owner.items.clone(), owner.text)
}

#[cfg_attr(r2cs, r2cs_immutable)]
pub struct ItemsOwner {
    pub items: Items,
    pub text: String,
}

pub fn move_field(value: Items) {
    let items = value.items; //~ ERROR r2cs_unsupported_move_out_of_immutable
    take_vec(items);
}

pub fn move_argument(value: Items) {
    take_vec(value.items); //~ ERROR r2cs_unsupported_move_out_of_immutable
}

pub fn move_return(value: Items) -> Option<u32> {
    value.name //~ ERROR r2cs_unsupported_move_out_of_immutable
}

pub fn move_iterate(value: Items) {
    for item in value.items {} //~ ERROR r2cs_unsupported_move_out_of_immutable
}

pub fn move_pattern(value: Items) {
    let Items { mut items, .. } = value; //~ ERROR r2cs_unsupported_move_out_of_immutable
    items.push(String::new());
}

pub fn ref_mut_pattern(value: &mut Items) {
    let Items { items, .. } = value; //~ ERROR r2cs_unsupported_move_out_of_immutable
    items.push(String::new());
}

pub fn write_element(mut value: Items) {
    value.items[0].push('a'); //~ ERROR r2cs_unsupported_write_through_value_type_ref
    value.items.push(String::new()); //~ ERROR r2cs_unsupported_write_into_immutable
    value.items[0] = String::new(); //~ ERROR r2cs_unsupported_write_into_immutable
}

pub fn write_immutable(mut frozen: Frozen) -> Frozen {
    frozen.number = 1; //~ ERROR r2cs_unsupported_write_into_immutable
    frozen.name.push('a'); //~ ERROR r2cs_unsupported_write_into_immutable
    frozen.nickname.take(); //~ ERROR r2cs_unsupported_write_into_immutable
    std::mem::take(&mut frozen.nickname); //~ ERROR r2cs_unsupported_write_into_immutable
    // shared borrows are reads
    let _: (&u32, &String) = (&frozen.number, &frozen.name);
    // a variable takes another value
    let other = frozen.clone();
    frozen = other;
    frozen
}

pub fn replace_immutable(kind: &mut FrozenKind, frozen: &mut Frozen) {
    frozen.number += 1; //~ ERROR r2cs_unsupported_write_into_immutable
    *kind = FrozenKind::Number(1); //~ ERROR r2cs_unsupported_assignment_through_reference
}
