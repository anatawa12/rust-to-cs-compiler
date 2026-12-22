//! Items in unusual places: inside fn bodies, and impls the transpiler finds by their shape.

use std::marker::PhantomData;

// Items in a fn body are in a block module, named from the class path of the module. Two fns
// have a `Local` of their own.
#[cfg_attr(test, test)]
pub fn test_block_items() {
    struct Local(i32);
    impl Local {
        fn get(&self) -> i32 {
            self.0
        }
    }
    assert!(Local(3).get() == 3);
    assert!(other_block_items() == "other");
}

fn other_block_items() -> &'static str {
    struct Local(&'static str);
    impl Local {
        fn get(&self) -> &'static str {
            self.0
        }
    }
    Local("other").get()
}

// A trait in a fn body, with a default method: hoisted out of the method, into the class of its
// module
#[cfg_attr(test, test)]
pub fn test_block_trait() {
    trait Named {
        fn name(&self) -> String;
        fn greeting(&self) -> String {
            format!("hello, {}", self.name())
        }
    }
    struct World;
    impl Named for World {
        fn name(&self) -> String {
            "world".to_string()
        }
    }
    assert!(World.greeting() == "hello, world");
}

// The derives of a type in a fn body
#[cfg_attr(test, test)]
pub fn test_block_derive() {
    #[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
    struct Point {
        x: i32,
        y: i32,
    }
    let a = Point { x: 1, y: 2 };
    let b = a.clone();
    assert!(a == b);
    assert!(a != Point::default());
    assert!(format!("{a:?}") == "Point { x: 1, y: 2 }");
    let mut set = std::collections::HashSet::new();
    set.insert(a);
    assert!(set.contains(&b));
}

// `IntoIterator` for `&Bag` only, not for `Bag`: `for x in &bag` uses it
pub struct Bag {
    items: Vec<i32>,
}

impl<'a> IntoIterator for &'a Bag {
    type Item = &'a i32;
    type IntoIter = std::slice::Iter<'a, i32>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

#[cfg_attr(test, test)]
pub fn test_ref_into_iterator() {
    let bag = Bag {
        items: vec![1, 2, 3],
    };
    let mut sum = 0;
    for x in &bag {
        sum += *x;
    }
    assert!(sum == 6);
}

// The associated type of a trait with an argument other than `Self` (`E` of `IntoValue<E>`), on
// the item of an iterator, as serde's `SeqDeserializer`
pub trait IntoValue<E> {
    type Value;
    fn into_value(self) -> Self::Value;
}

pub struct Twice;
pub struct Negate;

impl IntoValue<Twice> for i32 {
    type Value = i64;
    fn into_value(self) -> i64 {
        self as i64 * 2
    }
}

impl IntoValue<Negate> for i32 {
    type Value = i32;
    fn into_value(self) -> i32 {
        -self
    }
}

pub struct Values<I, E>
where
    I: Iterator,
{
    iter: I,
    marker: PhantomData<E>,
}

impl<I, E> Values<I, E>
where
    I: Iterator,
{
    pub fn new(iter: I) -> Self {
        Values {
            iter,
            marker: PhantomData,
        }
    }
}

impl<I, T, E> Values<I, E>
where
    I: Iterator<Item = T>,
    T: IntoValue<E>,
{
    pub fn next_value(&mut self) -> Option<T::Value> {
        self.iter.next().map(IntoValue::into_value)
    }
}

#[cfg_attr(test, test)]
pub fn test_assoc_with_trait_args() {
    let mut twice = Values::<_, Twice>::new(vec![1, 2].into_iter());
    assert!(twice.next_value() == Some(2i64));
    assert!(twice.next_value() == Some(4i64));
    assert!(twice.next_value().is_none());
    let mut negate = Values::<_, Negate>::new(vec![5].into_iter());
    assert!(negate.next_value() == Some(-5));
}

// An inherent impl whose type parameter has another name than the type's
pub struct Cell<T> {
    value: T,
}

impl<U: Clone> Cell<U> {
    pub fn get(&self) -> U {
        self.value.clone()
    }
}

#[cfg_attr(test, test)]
pub fn test_inherent_impl_param_name() {
    let cell = Cell { value: "x".to_string() };
    assert!(cell.get() == "x");
}
