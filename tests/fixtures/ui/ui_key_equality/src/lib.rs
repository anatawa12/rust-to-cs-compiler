use std::collections::{HashMap, HashSet};

// the equality of `Vec` in C# compares the references
pub fn vec_keys() -> usize {
    let map = HashMap::<Vec<u8>, i32>::new(); //~ ERROR r2cs_unsupported_key_equality
    map.len()
}

#[derive(PartialEq, Eq, Hash)]
pub struct Generic<T>(T);

pub fn collected() -> usize {
    let set: HashSet<Generic<i32>> = [Generic(1)].into_iter().collect(); //~ ERROR r2cs_unsupported_key_equality
    set.len()
}

#[derive(PartialEq, Eq, Hash)]
pub struct Id(u32);

pub fn supported() -> usize {
    let mut map = HashMap::<(String, Id), i32>::new();
    map.insert((String::new(), Id(1)), 2);
    map.len()
}
