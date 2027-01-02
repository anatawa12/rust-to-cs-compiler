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

// A method's type parameter of the same name as one of the class (`P_T` of `Cell<U>`)
impl<U: Clone> Cell<U> {
    pub fn pair<T: Clone>(&self, other: &T) -> (U, T) {
        (self.value.clone(), other.clone())
    }
}

#[cfg_attr(test, test)]
pub fn test_method_param_name() {
    let cell = Cell { value: 1u8 };
    let (a, b) = cell.pair(&"b".to_string());
    assert!(a == 1);
    assert!(b == "b");
}

// A default method's type parameter of the same name as one of the impl: in one scope in C#
pub trait Source {
    fn next_raw(&mut self) -> i32;
    fn next<T: From<i32>>(&mut self) -> T {
        T::from(self.next_raw())
    }
}

pub struct Counter<T> {
    n: i32,
    marker: PhantomData<T>,
}

impl<T> Source for Counter<T> {
    fn next_raw(&mut self) -> i32 {
        self.n += 1;
        self.n
    }
}

#[cfg_attr(test, test)]
pub fn test_default_method_param_name() {
    let mut counter = Counter::<u8> {
        n: 0,
        marker: PhantomData,
    };
    let a: i64 = counter.next();
    let b: i64 = counter.next();
    assert!(a + b == 3);
}

// An iterator with bounds of witness traits too (`I: Iterator + Clone`) is erased to
// `IEnumerator`, with the witnesses of that C# type (only declared: no witness clones an
// `IEnumerator`)
#[derive(Clone, Debug)]
pub struct Batches<I: Iterator> {
    iter: I,
    size: usize,
}

impl<I: Iterator> Batches<I> {
    pub fn next_batch(&mut self) -> Vec<I::Item> {
        self.iter.by_ref().take(self.size).collect()
    }
}

#[cfg_attr(test, test)]
pub fn test_erased_iterator_with_bounds() {
    let mut batches = Batches {
        iter: vec![1, 2, 3].into_iter(),
        size: 2,
    };
    assert!(batches.next_batch() == vec![1, 2]);
    assert!(batches.next_batch() == vec![3]);
}

// An iterator that returns `Some` again after `None`: `fuse` stops at the first `None`
pub struct Blinking {
    n: u32,
}

impl Iterator for Blinking {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        self.n += 1;
        if self.n % 2 == 0 { None } else { Some(self.n) }
    }
}

#[cfg_attr(test, test)]
pub fn test_fuse() {
    let mut blinking = Blinking { n: 0 };
    assert!(blinking.next() == Some(1));
    assert!(blinking.next() == None);
    assert!(blinking.next() == Some(3));
    let mut fused = Blinking { n: 0 }.fuse();
    assert!(fused.next() == Some(1));
    assert!(fused.next() == None);
    assert!(fused.next() == None);
}

// An impl that erases a type parameter of the struct (`I: Iterator` on `struct Seq<I, E>`, as
// serde's `SeqDeserializer`): its methods with `self` are extension methods, as the class has
// `P_I`. `Fuse<I>` is the C# type of `I`.
pub struct Seq<I, E> {
    iter: std::iter::Fuse<I>,
    count: usize,
    marker: PhantomData<E>,
}

impl<I: Iterator, E> Seq<I, E> {
    pub fn new(iter: I) -> Self {
        Seq {
            iter: iter.fuse(),
            count: 0,
            marker: PhantomData,
        }
    }

    pub fn next_item(&mut self) -> Option<I::Item> {
        let item = self.iter.next();
        if item.is_some() {
            self.count += 1;
        }
        item
    }
}

impl<I, E> Seq<I, E>
where
    I: Iterator,
    E: From<usize>,
{
    pub fn end(self) -> Result<usize, E> {
        let remaining = self.iter.count();
        if remaining == 0 { Ok(self.count) } else { Err(E::from(remaining)) }
    }
}

#[derive(PartialEq, Debug)]
pub struct Remaining(usize);

impl From<usize> for Remaining {
    fn from(n: usize) -> Remaining {
        Remaining(n)
    }
}

#[cfg_attr(test, test)]
pub fn test_erased_in_impl() {
    let mut seq = Seq::<_, Remaining>::new(Blinking { n: 0 });
    assert!(seq.next_item() == Some(1));
    // `Fuse`: no item after the first `None`
    assert!(seq.next_item() == None);
    assert!(seq.next_item() == None);
    assert!(seq.end() == Ok(1));
    let mut seq = Seq::<_, Remaining>::new(vec![1, 2, 3].into_iter());
    assert!(seq.next_item() == Some(1));
    assert!(seq.end() == Err(Remaining(2)));
}

// items that r2cs-attrs.toml (of this fixture, next to Cargo.toml) gives r2cs attributes to
pub mod injected_attrs {
    // the clone of an `r2cs_immutable` value is the value itself
    #[cfg_attr(r2cs, r2cs_immutable)]
    #[derive(Clone, PartialEq)]
    pub struct Frozen {
        name: String,
        number: Option<u32>,
    }

    #[cfg_attr(test, test)]
    pub fn test_immutable() {
        let value = Frozen { name: String::from("a"), number: Some(1) };
        let values = vec![value.clone(), value];
        assert!(values.clone()[0] == values[1]);
    }

    // `unused` has `r2cs_skip`: the class does not have it, and the derives do not use it
    #[derive(Clone, Default, PartialEq)]
    pub struct Fields {
        used: u32,
        unused: u32,
    }

    #[cfg_attr(test, test)]
    pub fn test_skipped_field() {
        let fields = Fields::default();
        assert!(fields.clone() == fields);
        assert!(fields.used == 0);
    }

    // variants with `r2cs_skip`: they have no class, and the arms that only match them are removed
    #[derive(Clone, PartialEq, Debug)]
    pub enum Operation {
        Keep,
        Gone,
        With(u32),
        GoneWith { n: u32 },
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Level {
        Low = 1,
        Gone = 2,
        High = 3,
    }

    fn weight(op: &Operation) -> u32 {
        match op {
            Operation::Gone => 100,
            Operation::Keep | Operation::Gone => 1,
            Operation::With(n) => *n,
            Operation::GoneWith { n } => *n,
        }
    }

    fn nested(op: Option<Operation>) -> u32 {
        match op {
            Some(Operation::Gone) => 100,
            Some(op) => weight(&op),
            None => 0,
        }
    }

    pub fn check_skipped_variants() {
        assert!(weight(&Operation::Keep) == 1 && weight(&Operation::With(2)) == 2);
        assert!(nested(Some(Operation::With(3))) == 3 && nested(None) == 0);
        assert!(Operation::With(4).clone() == Operation::With(4));
        assert!(Operation::With(4) != Operation::Keep);
        let level = Level::High;
        assert!(matches!(level, Level::High | Level::Gone) && level as u32 == 3);
        assert!(
            match Level::Low {
                Level::Gone => 0,
                Level::Low => 1,
                Level::High => 2,
            } == 1
        );
    }

    pub struct Skipped;

    // `r2cs_skip`: a cfg on the OS is not reported in an item that is not transpiled
    #[cfg_attr(windows, allow(dead_code))]
    impl Skipped {
        pub fn on_this_os() -> bool {
            true
        }
    }

    // `r2cs_skip`: not transpiled (assigning a struct through `&mut` is not supported)
    pub fn skipped(s: &mut Skipped) {
        *s = Skipped;
    }

    // `r2cs_name_override`
    pub fn renamed() -> i32 {
        42
    }

    // `r2cs_cs` on a function in the body of a function (not on the one of the same name in the
    // function in it)
    pub fn with_nested() -> i32 {
        fn nested() -> i32 {
            fn nested() -> i32 {
                1
            }
            nested() + 1
        }
        nested()
    }

    // `r2cs_cs` on a function of a derived impl, with the parameters of the method of the trait
    // (the C# body writes what the derive does)
    #[derive(Debug)]
    pub struct Derived {
        pub value: i32,
    }
}

#[cfg_attr(test, test)]
pub fn test_injected_attrs() {
    injected_attrs::check_skipped_variants();
    let _ = injected_attrs::Skipped;
    assert!(injected_attrs::renamed() == 42);
    assert!(injected_attrs::with_nested() == 2);
    assert!(format!("{:?}", injected_attrs::Derived { value: 1 }) == "Derived { value: 1 }");
}

// `concat!` and `stringify!`, also in the expansion of a macro (as serde_core's `expecting`)
macro_rules! describe {
    ($ty:ident, $len:expr) => {
        concat!("a ", stringify!($ty), " of length ", $len)
    };
}

#[cfg_attr(test, test)]
pub fn test_builtin_literal_macros() {
    assert!(concat!("a", 1, 'b', true) == "a1btrue");
    // (the spaces around punctuation are ra's: `stringify!(Vec<u8>)` is "Vec < u8 >" in C#)
    assert!(stringify!(u8) == "u8");
    assert!(describe!(array, 3) == "a array of length 3");
}

// the value of `!` where a value is expected (serde_core's `private::doc::Error`)
pub struct Never;

impl std::fmt::Display for Never {
    fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result {
        unimplemented!()
    }
}

fn never_or(value: Option<i32>) -> i32 {
    match value {
        Some(v) => v,
        None => panic!("none"),
    }
}

fn never_message() -> &'static str {
    unimplemented!()
}

#[cfg_attr(test, test)]
pub fn test_never_value() {
    assert!(never_or(Some(1)) == 1);
    let _ = never_message as fn() -> &'static str;
}

// impls for the arrays of each length (as serde_core's `[T; 0]` .. `[T; 32]`): the witnesses are
// named with the length
pub trait Describe {
    fn describe(&self) -> String;
}

impl<T> Describe for [T; 0] {
    fn describe(&self) -> String {
        "empty".to_string()
    }
}

impl<T: std::fmt::Debug> Describe for [T; 2] {
    fn describe(&self) -> String {
        format!("pair {:?} {:?}", self[0], self[1])
    }
}

fn describe_it<D: Describe>(value: &D) -> String {
    value.describe()
}

#[cfg_attr(test, test)]
pub fn test_array_impls_by_length() {
    let empty: [i32; 0] = [];
    assert!(describe_it(&empty) == "empty");
    assert!(describe_it(&[1, 2]) == "pair 1 2");
}

// statements, match arms and tails whose `#[cfg]` is disabled (`cfg(any())` is false), as
// serde_json's `#[cfg(feature = "raw_value")]`: rust-analyzer does not lower them
#[allow(dead_code)]
enum Code {
    A,
    #[cfg(any())]
    B,
}

fn cfg_disabled(code: Code, value: i32) -> i32 {
    #[cfg(any())]
    {
        if value == 0 {
            return not_here();
        }
    }
    let by_code = match code {
        Code::A => 1,
        #[cfg(any())]
        Code::B => unreachable!(),
    };
    // without the tail, the last expression statement is the tail
    let picked = {
        #[cfg(all())]
        {
            value + by_code
        }
        #[cfg(any())]
        {
            not_here()
        }
    };
    picked
}

#[cfg(any())]
fn not_here() -> i32 {
    0
}

#[cfg_attr(test, test)]
pub fn test_cfg_disabled() {
    assert!(cfg_disabled(Code::A, 2) == 3);
}

// an associated const of a witness trait, read through the type parameter (serde_json's
// `R::should_early_return_if_failed`)
pub trait Flagged {
    const FLAG: bool;
}

pub struct Yes;
pub struct No;

impl Flagged for Yes {
    const FLAG: bool = true;
}

impl Flagged for No {
    const FLAG: bool = false;
}

fn flag_of<T: Flagged>() -> bool {
    T::FLAG
}

#[cfg_attr(test, test)]
pub fn test_trait_const() {
    assert!(flag_of::<Yes>());
    assert!(!flag_of::<No>());
}

// a `()` parameter pattern (serde_json's `fn from((): ())`)
fn from_unit((): ()) -> i32 {
    7
}

#[cfg_attr(test, test)]
pub fn test_unit_parameter() {
    assert!(from_unit(()) == 7);
}

// `mem::replace` through a reference variable to an enum (serde_json's `Value::take`)
#[derive(PartialEq, Debug)]
pub enum Slot {
    Empty,
    Full(i32),
}

fn take_slot(slot: &mut Slot) -> Slot {
    std::mem::replace(slot, Slot::Empty)
}

#[cfg_attr(test, test)]
pub fn test_replace_through_reference() {
    let mut slot = Slot::Full(3);
    let old = take_slot(&mut slot);
    assert!(old == Slot::Full(3));
    assert!(slot == Slot::Empty);
}

// a match arm whose block ends with an `if` that has statements, in an expression
fn nested_statements(c: u8, positive: bool, n: u64) -> Option<i64> {
    Some(match c {
        b'.' => 0,
        _ => {
            if positive {
                n as i64
            } else {
                let neg = (n as i64).wrapping_neg();
                if neg >= 0 { 1 } else { neg }
            }
        }
    })
}

#[cfg_attr(test, test)]
pub fn test_nested_statement_form() {
    assert!(nested_statements(b'.', true, 5) == Some(0));
    assert!(nested_statements(b'1', true, 5) == Some(5));
    assert!(nested_statements(b'1', false, 5) == Some(-5));
}

// `into_iter` of `&T` when `T` has its own `IntoIterator` (serde_json's `MapRefDeserializer`):
// the `iter()` of the type
pub struct Sack(Vec<i32>);

impl Sack {
    pub fn iter(&self) -> std::slice::Iter<'_, i32> {
        self.0.iter()
    }
}

impl IntoIterator for Sack {
    type Item = i32;
    type IntoIter = std::vec::IntoIter<i32>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Sack {
    type Item = &'a i32;
    type IntoIter = std::slice::Iter<'a, i32>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

fn sum_by_ref(bag: &Sack) -> i32 {
    bag.into_iter().copied().sum()
}

#[cfg_attr(test, test)]
pub fn test_ref_into_iter() {
    let bag = Sack(vec![1, 2, 3]);
    assert!(sum_by_ref(&bag) == 6);
    assert!(bag.into_iter().count() == 3);
}

// `core::panic!` (the one of `no_std` crates, as serde_json's)
fn core_panic(fail: bool) -> i32 {
    if fail {
        core::panic!("failed {}", 1);
    }
    1
}

#[cfg_attr(test, test)]
pub fn test_core_panic() {
    assert!(core_panic(false) == 1);
}

// `Self` in a pattern is the struct of the impl
pub struct Pair2 {
    pub left: i32,
    pub right: i32,
}

pub struct Wrapped(pub i32);

impl Pair2 {
    pub fn sum(self) -> i32 {
        let Self { left, right } = self;
        left + right
    }
}

impl Wrapped {
    pub fn get(&self) -> i32 {
        let Self(value) = self;
        *value
    }
}

#[cfg_attr(test, test)]
pub fn test_self_pattern() {
    assert!(Pair2 { left: 1, right: 2 }.sum() == 3);
    assert!(Wrapped(4).get() == 4);
}

// slice patterns with the rest at the start, the middle and the end
fn ends(values: &[i32]) -> (i32, i32) {
    match values {
        [] => (0, 0),
        [only] => (*only, *only),
        [first, .., last] => (*first, *last),
    }
}

fn last_of(values: &[i32]) -> i32 {
    if let [.., last] = values { *last } else { -1 }
}

fn first_of(values: &[i32]) -> i32 {
    if let [first, ..] = values { *first } else { -1 }
}

#[cfg_attr(test, test)]
pub fn test_slice_rest_pattern() {
    assert!(ends(&[]) == (0, 0));
    assert!(ends(&[5]) == (5, 5));
    assert!(ends(&[1, 2, 3]) == (1, 3));
    assert!(last_of(&[1, 2, 3]) == 3);
    assert!(last_of(&[]) == -1);
    assert!(first_of(&[7, 8]) == 7);
}

// `VecDeque` (a ring buffer in exalloc): growing while wrapped around, both ends, retain
#[cfg_attr(test, test)]
pub fn test_vec_deque() {
    use std::collections::VecDeque;

    let mut deque = VecDeque::new();
    // (the runtime iterates ranges of `usize` only)
    for i in 0..3usize {
        deque.push_back(i as i32);
    }
    assert!(deque.pop_front() == Some(0));
    // wraps around the 4 slots, then grows
    for i in 3..10usize {
        deque.push_back(i as i32);
    }
    deque.push_front(1);
    deque.push_front(0);
    let all: Vec<i32> = deque.iter().copied().collect();
    assert!(all == vec![0, 1, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert!(deque.len() == 11);
    assert!(deque.pop_back() == Some(9));

    deque.retain(|x| x % 2 == 0);
    let even: Vec<i32> = deque.iter().copied().collect();
    assert!(even == vec![0, 2, 4, 6, 8]);

    // `for x in &deque` does not consume it (the C# `GetEnumerator` is the by-value `into_iter`)
    let mut sum = 0;
    for x in &deque {
        sum += *x;
    }
    assert!(sum == 20);
    assert!(deque.len() == 5);

    let mut collected: VecDeque<&str> = ["a", "b"].iter().copied().collect();
    collected.extend(["c"].iter());
    assert!(collected.pop_front() == Some("a"));
    assert!(collected.pop_back() == Some("c"));
    assert!(collected.pop_back() == Some("b"));
    assert!(collected.pop_back().is_none());
    assert!(collected.is_empty());
}

// `mem::take` and `mem::swap` through reference variables (enums, `Vec`)
fn take_option(slot: &mut Option<i32>) -> Option<i32> {
    std::mem::take(slot)
}

fn swap_vecs(a: &mut Vec<i32>, b: &mut Vec<i32>) {
    std::mem::swap(a, b);
}

fn swap_slots(a: &mut Slot, b: &mut Slot) {
    std::mem::swap(a, b);
}

#[cfg_attr(test, test)]
pub fn test_take_swap_through_reference() {
    let mut slot = Some(3);
    assert!(take_option(&mut slot) == Some(3));
    assert!(slot.is_none());

    let mut a = vec![1, 2];
    let mut b = vec![3];
    swap_vecs(&mut a, &mut b);
    assert!(a == vec![3]);
    assert!(b == vec![1, 2]);

    let mut x = Slot::Full(1);
    let mut y = Slot::Empty;
    swap_slots(&mut x, &mut y);
    assert!(x == Slot::Empty);
    assert!(y == Slot::Full(1));
}

// `Vec<T> == [U; N]` and `== &[U; N]`
#[cfg_attr(test, test)]
pub fn test_vec_eq_array() {
    let values = vec![1, 2, 3];
    assert!(values == [1, 2, 3]);
    assert!(values != [1, 2]);
    assert!(values == &[1, 2, 3]);
    let names = vec!["a".to_string()];
    assert!(names == ["a"]);
}

// `*x` coerced where it is used (`&&[i32; 2]` deref to `&[i32; 2]`, then unsized to `&[i32]`)
fn first_through_ref(values: &&[i32; 2]) -> i32 {
    let slice: &[i32] = *values;
    slice[0]
}

#[cfg_attr(test, test)]
pub fn test_deref_then_coerce() {
    assert!(first_through_ref(&&[4, 5]) == 4);
}

// ranges of integers other than `usize`, as loops and as iterators
#[cfg_attr(test, test)]
pub fn test_integer_ranges() {
    let mut sum = 0i32;
    for i in 0..4i32 {
        sum += i;
    }
    assert!(sum == 6);
    let mut down = Vec::new();
    for i in -2..=1i64 {
        down.push(i);
    }
    assert!(down == vec![-2, -1, 0, 1]);
    let doubled: Vec<u32> = (1..4u32).map(|x| x * 2).collect();
    assert!(doubled == vec![2, 4, 6]);
    let mut bytes = Vec::new();
    for b in 250..=255u8 {
        bytes.push(b);
    }
    assert!(bytes.len() == 6);
}

// `iter::from_fn` and `Option::get_or_insert_with` (written in Rust in excore)
#[cfg_attr(test, test)]
pub fn test_from_fn_and_get_or_insert_with() {
    let mut count = 0;
    let values: Vec<i32> = std::iter::from_fn(|| {
        count += 1;
        if count <= 3 { Some(count) } else { None }
    })
    .collect();
    assert!(values == vec![1, 2, 3]);

    let mut slot: Option<String> = None;
    slot.get_or_insert_with(|| "first".to_string());
    slot.get_or_insert_with(|| "second".to_string());
    assert!(slot.as_deref() == Some("first"));
}

// `str::from_utf8` and `Utf8Error` (written in Rust in excore), and `contains` of ranges
#[cfg_attr(test, test)]
pub fn test_from_utf8_errors() {
    assert!(std::str::from_utf8(b"caf\xc3\xa9") == Ok("café"));

    let invalid = std::str::from_utf8(b"ab\xffcd").unwrap_err();
    assert!(invalid.valid_up_to() == 2);
    assert!(invalid.error_len() == Some(1));
    assert!(invalid.to_string() == "invalid utf-8 sequence of 1 bytes from index 2");
    assert!(format!("{:?}", invalid) == "Utf8Error { valid_up_to: 2, error_len: Some(1) }");

    // cut by the end: `error_len` is `None`
    let incomplete = std::str::from_utf8(b"a\xe3\x81").unwrap_err();
    assert!(incomplete.valid_up_to() == 1);
    assert!(incomplete.error_len().is_none());
    assert!(incomplete.to_string() == "incomplete utf-8 byte sequence from index 1");

    // a surrogate (`\xed\xa0\x80`) and an overlong form (`\xe0\x80\x80`) are invalid
    assert!(std::str::from_utf8(b"\xed\xa0\x80").unwrap_err().error_len() == Some(1));
    assert!(std::str::from_utf8(b"\xe0\x80\x80").unwrap_err().error_len() == Some(1));
    assert!(std::str::from_utf8(b"\xe3\x81\x41").unwrap_err().error_len() == Some(2));

    assert!((1..=3u8).contains(&3));
    assert!(!(1..3u8).contains(&3));
}

// `FromUtf8Error` (its Debug and Display written in Rust in exalloc)
#[cfg_attr(test, test)]
pub fn test_from_utf8_error_of_string() {
    let error = String::from_utf8(vec![b'a', 0xff]).unwrap_err();
    assert!(error.to_string() == "invalid utf-8 sequence of 1 bytes from index 1");
    assert!(
        format!("{:?}", error)
            == "FromUtf8Error { bytes: [97, 255], error: Utf8Error { valid_up_to: 1, error_len: Some(1) } }"
    );
    assert!(error.utf8_error().valid_up_to() == 1);
    assert!(error.into_bytes() == vec![b'a', 0xff]);
}

// an inherent impl with type parameters on concrete arguments: its methods are extension methods
// with the parameters of the impl
pub struct Holder<T>(T);

impl<T: Clone> Holder<Vec<T>> {
    pub fn first_or(&self, fallback: T) -> T {
        self.0.first().cloned().unwrap_or(fallback)
    }
}

#[cfg_attr(test, test)]
pub fn test_impl_params_on_concrete_args() {
    assert!(Holder(vec![3, 4]).first_or(0) == 3);
    assert!(Holder(Vec::<i32>::new()).first_or(9) == 9);

    let some: Option<Result<i32, String>> = Some(Ok(1));
    assert!(some.transpose() == Ok(Some(1)));
    let none: Option<Result<i32, String>> = None;
    assert!(none.transpose() == Ok(None));
    assert!(Some(Some(5)).flatten() == Some(5));
    let nested: Result<Result<i32, String>, String> = Ok(Err("e".to_string()));
    assert!(nested.flatten() == Err("e".to_string()));
}

// the inherent methods of primitives written in excore (`r2cs_inherent`)
#[cfg_attr(test, test)]
pub fn test_primitive_inherent_methods() {
    let nan = f64::NAN;
    assert!(nan.is_nan());
    assert!(!1.5f64.is_nan());
    assert!(f64::INFINITY.is_infinite());
    assert!(!f64::NEG_INFINITY.is_finite());
    assert!(2.0f64.is_finite());
    assert!((-0.0f64).is_sign_negative());
    assert!(0.0f64.is_sign_positive());
    assert!(3.0f64.copysign(-1.0) == -3.0);
    assert!(1e-310f64.classify() == std::num::FpCategory::Subnormal);
    assert!(0.0f32.classify() == std::num::FpCategory::Zero);
    assert!(f32::NAN.classify() == std::num::FpCategory::Nan);
    assert!(b'7'.is_ascii_digit());
    assert!(!b'a'.is_ascii_digit());
}

// the `str` methods written in excore
#[cfg_attr(test, test)]
pub fn test_str_methods() {
    assert!(" \u{3000}a b\t\n".trim() == "a b");
    assert!("\u{a0} x ".trim_start() == "x ");
    let lines: Vec<&str> = "a\r\nb\n\nc\r".lines().collect();
    assert!(lines == vec!["a", "b", "", "c\r"]);
    assert!("".lines().next().is_none());
    let parts: Vec<&str> = "a,b,,c".split(',').collect();
    assert!(parts == vec!["a", "b", "", "c"]);
    let parts: Vec<&str> = "a::b".split("::").collect();
    assert!(parts == vec!["a", "b"]);
    let parts: Vec<&str> = "é→é".split('→').collect();
    assert!(parts == vec!["é", "é"]);
    assert!("k=v=w".split_once('=') == Some(("k", "v=w")));
    assert!("k=>v".split_once("=>") == Some(("k", "v")));
    assert!("kv".split_once('=').is_none());
    assert!("prefix-rest".strip_prefix("prefix-") == Some("rest"));
    assert!("ab".strip_prefix("abc").is_none());
    assert!("abc".starts_with("ab") && "abc".starts_with('a') && !"abc".starts_with('b'));
    assert!("abc".ends_with("bc") && "abc".ends_with('c') && !"abc".ends_with("ab"));
    assert!("añb".contains('ñ') && !"ab".contains('c'));
}

// Rust calling C#: a type that is a C# type (`r2cs_cs_type`) and functions whose body in C# is an
// expression (`r2cs_cs`). The Rust bodies are what runs in Rust.
pub mod cs_calls {
    #[cfg_attr(r2cs, r2cs_cs_type = "System.Text.StringBuilder")]
    pub struct Builder {
        text: String,
    }

    impl Builder {
        #[cfg_attr(r2cs, r2cs_cs = "new System.Text.StringBuilder()")]
        pub fn new() -> Builder {
            Builder { text: String::new() }
        }

        #[cfg_attr(r2cs, r2cs_cs = "{self}.Append({s}.ToString())")]
        pub fn push_str(&mut self, s: &str) {
            self.text.push_str(s);
        }

        #[cfg_attr(r2cs, r2cs_cs = "(usize){self}.Length")]
        pub fn len(&self) -> usize {
            self.text.len()
        }

        pub fn push_twice(&mut self, s: &str) {
            self.push_str(s);
            self.push_str(s);
        }
    }

    impl Clone for Builder {
        #[cfg_attr(r2cs, r2cs_cs = "new System.Text.StringBuilder({self}.ToString())")]
        fn clone(&self) -> Self {
            Builder { text: self.text.clone() }
        }
    }

    #[cfg_attr(r2cs, r2cs_cs = "System.Math.Max({a}, {b})")]
    pub fn max(a: i32, b: i32) -> i32 {
        if a < b { b } else { a }
    }

    #[cfg_attr(test, test)]
    pub fn test_cs_calls() {
        assert!(max(3, 5) == 5);
        let mut builder = Builder::new();
        builder.push_twice("ab");
        let copy = builder.clone();
        builder.push_str("c");
        assert!(builder.len() == 5);
        assert!(copy.len() == 4);
    }
}

// an `else if` chain of four conditions as the value of a `let`
fn else_if_chain(a: bool, b: bool, c: bool) -> i32 {
    let value = if a {
        1 // first
    } else if b && c {
        2
    } else if b {
        4
    } else if c {
        5
    } else {
        3
    };
    value
}

#[cfg_attr(test, test)]
pub fn test_else_if_chain() {
    assert!(else_if_chain(true, true, true) == 1);
    assert!(else_if_chain(false, true, true) == 2);
    assert!(else_if_chain(false, true, false) == 4);
    assert!(else_if_chain(false, false, true) == 5);
    assert!(else_if_chain(false, false, false) == 3);
}

// string literal patterns compile to C# string constants of the bytes (`RustStr{ByteChars:..}`, `{ByteChars:..}`)
fn str_kind(s: &str, n: u8) -> u8 {
    match (s, n) {
        ("ab", 0) => 1,
        ("ab", _) => 2,
        ("あ\"\\", _) => 3,
        ("", _) => 4,
        _ => 0,
    }
}

fn bytes_kind(b: &[u8]) -> u8 {
    match b {
        b"ab" => 1,
        b"\xff\x00\x80" => 2,
        b"" => 3,
        _ => 0,
    }
}

#[cfg_attr(test, test)]
pub fn test_string_literal_patterns() {
    assert!(str_kind("ab", 0) == 1);
    assert!(str_kind("ab", 1) == 2);
    assert!(str_kind("あ\"\\", 0) == 3);
    assert!(str_kind("", 0) == 4);
    assert!(str_kind("abc", 0) == 0);
    assert!(bytes_kind(b"ab") == 1);
    assert!(bytes_kind(&[0xff, 0x00, 0x80]) == 2);
    assert!(bytes_kind(b"") == 3);
    assert!(bytes_kind(&[0xff, 0x00]) == 0);
    let array: [u8; 2] = *b"ab";
    assert!(matches!(array, [b'a', b'b']));
}

// two-arm matches on Result / Option in statement form become `TryHelper.Unwrap` in C#, in either
// order of the arms
fn unwrap_matches(r: Result<i32, &str>, o: Option<i32>) -> i32 {
    let a = match r {
        Err(e) if e.is_empty() => return -100,
        Err(e) => e.as_bytes().len() as i32,
        Ok(v) => v,
    };
    let b = match o {
        None => return a - 1,
        Some(v) => v * 10,
    };
    let c = match r {
        Ok(_) => 1,
        Err(_) => return a + b + 2,
    };
    let d = match o {
        Some(_) => 3,
        None => return -4,
    };
    a + b + c + d
}

fn add_one(o: Option<i32>) -> Option<i32> {
    Some(o? + 1)
}

fn unwrap_question(r: Result<i32, &'static str>, o: Option<i32>) -> Result<i32, &'static str> {
    let v = r?;
    Ok(v + add_one(o).unwrap_or(0))
}

// `Ok(e?)` and `Some(e?)` of the same type are `e`; one that converts the error is not
fn rewrap(r: Result<i32, &'static str>) -> Result<i32, &'static str> {
    Ok(r?)
}

fn rewrap_some(o: Option<i32>) -> Option<i32> {
    Some(o?)
}

fn rewrap_from(r: Result<i32, u8>) -> Result<i32, u32> {
    Ok(r?)
}

#[cfg_attr(test, test)]
pub fn test_rewrapped_try() {
    assert!(rewrap(Ok(1)) == Ok(1));
    assert!(rewrap(Err("e")) == Err("e"));
    assert!(rewrap_some(Some(2)) == Some(2));
    assert!(rewrap_some(None).is_none());
    assert!(rewrap_from(Ok(3)) == Ok(3));
    assert!(rewrap_from(Err(4)) == Err(4u32));
}

#[cfg_attr(test, test)]
pub fn test_unwrap_matches() {
    assert!(unwrap_matches(Ok(5), Some(2)) == 5 + 20 + 1 + 3);
    assert!(unwrap_matches(Ok(5), None) == 4);
    assert!(unwrap_matches(Err("abc"), Some(2)) == 3 + 20 + 2);
    assert!(unwrap_matches(Err(""), Some(2)) == -100);
    assert!(unwrap_question(Ok(1), Some(2)) == Ok(4));
    assert!(unwrap_question(Ok(1), None) == Ok(1));
    assert!(unwrap_question(Err("x"), Some(2)) == Err("x"));
}

// consts of integers, `bool` and finite floats are C# `const`s; the others (out of the range of
// `nint` / `nuint` constants, not finite, `i128`) stay `static readonly`
pub mod const_literals {
    const MIN: i64 = i64::MIN;
    const MAX: u64 = u64::MAX;
    const NEG: i8 = -5;
    const SMALL: usize = 3 + 4;
    // out of the range of `int`, which `usize` is with `int_sizes`
    #[cfg(not(r2cs_int_sizes))]
    const BIG: usize = 1 << 40;
        #[cfg(not(r2cs_int_sizes))]
    const NEG_SIZE: isize = -(1 << 40);
    const FLAG: bool = !false;
    const HALF: f32 = 0.5;
    const TINY: f64 = 1e-300;
    const INF: f64 = f64::INFINITY;
    const WIDE: i128 = -1;
    const B: u8 = b'b';
    static TABLE: [u8; 4] = [B, 0, B, 1];

    #[cfg_attr(test, test)]
    pub fn test_const_literals() {
        assert!(MIN == -9223372036854775807 - 1);
        assert!(MAX == 18446744073709551615);
        assert!(NEG + 5 == 0);
        assert!(SMALL == 7);
                #[cfg(not(r2cs_int_sizes))]
        assert!(BIG == 1099511627776);
                #[cfg(not(r2cs_int_sizes))]
        assert!(NEG_SIZE == -1099511627776);
        assert!(FLAG);
        assert!(HALF * 2.0 == 1.0);
        assert!(TINY > 0.0 && TINY < 1e-299);
        assert!(INF > 1e308);
        assert!(WIDE < 0);
        assert!(TABLE[0] == 98 && TABLE[2] == 98 && TABLE[3] == 1);
    }
}

/// The functions returning a `Result` throw its error in C#; a `Result` is a value elsewhere.
mod throwing {
    use std::fmt;

    #[derive(Debug, PartialEq, Clone)]
    enum Failure {
        Parse,
        TooLarge(i32),
    }

    impl From<std::num::ParseIntError> for Failure {
        fn from(_: std::num::ParseIntError) -> Self {
            Failure::Parse
        }
    }

    impl From<String> for Failure {
        fn from(e: String) -> Self {
            Failure::TooLarge(e.as_bytes().len() as i32)
        }
    }

    impl fmt::Display for Failure {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Failure::Parse => f.write_str("parse"),
                Failure::TooLarge(x) => write!(f, "too large: {x}"),
            }
        }
    }

    fn small(x: i32) -> Result<i32, String> {
        if x > 100 { Err(format!("large {x}")) } else { Ok(x) }
    }

    fn check(x: i32) -> Result<(), String> {
        small(x)?;
        Ok(())
    }

    // `?` with the same error, and with `From`
    fn parse(s: &str) -> Result<i32, Failure> {
        let x: u32 = s.parse()?;
        Ok(small(x as i32)? + 1)
    }

    fn map_err(x: i32) -> Result<i32, Failure> {
        check(x).map_err(|e| Failure::TooLarge(e.as_bytes().len() as i32 * 10))?;
        small(x).map_err(|_| Failure::TooLarge(x))
    }

    fn map_err_block(x: i32) -> Result<i32, String> {
        small(x).map_err(|e| {
            let mut message = String::from("block ");
            message.push_str(&e);
            message
        })
    }

    // the value of a `loop` is returned
    fn looped(mut x: i32) -> Result<i32, String> {
        loop {
            x += 40;
            break match small(x) {
                Ok(x) if x < 50 => continue,
                Ok(x) => Ok(x),
                Err(e) => Err(e),
            };
        }
    }

    fn matched(x: i32) -> String {
        match small(x) {
            Ok(50) => "fifty".to_string(),
            Ok(x) if x < 0 => "negative".to_string(),
            Ok(x) => x.to_string(),
            Err(e) => e,
        }
    }

    fn if_let(x: i32) -> i32 {
        if let Ok(x) = small(x) { x } else { -1 }
    }

    fn if_let_err(x: i32) -> usize {
        if let Err(e) = check(x) {
            return e.as_bytes().len();
        }
        0
    }

    fn let_else(x: i32) -> i32 {
        let Ok(x) = small(x) else {
            return -2;
        };
        x * 2
    }

    // in the right of `&&`
    fn condition(a: bool, x: i32) -> bool {
        a && small(x).is_ok() && check(x).map(|()| true).unwrap_or(false)
    }

    // the error of the argument is not that of the call around it
    fn nested(x: i32) -> Result<i32, String> {
        small(small(x)? * 2).map_err(|e| format!("outer {e}"))
    }

    fn nested_match(x: i32) -> Result<i32, String> {
        match small(small(x)? * 2) {
            Ok(x) => Ok(x),
            Err(e) => Err(format!("outer {e}")),
        }
    }

    // values of `Result`: variables, fields, closures, generic types
    struct Holder {
        result: Result<i32, String>,
    }

    fn holder(x: i32) -> Holder {
        Holder { result: small(x) }
    }

    fn of_value(holder: Holder) -> Result<i32, Failure> {
        let x = holder.result?;
        Ok(x)
    }

    fn return_value(x: i32) -> Result<i32, String> {
        let result = small(x);
        if result.is_err() {
            return result;
        }
        result.map(|x| x + 1)
    }

    fn apply<R>(f: impl Fn(i32) -> R, x: i32) -> R {
        f(x)
    }

    fn closures(x: i32) -> Result<i32, String> {
        let add = |y: i32| -> Result<i32, String> {
            let x = small(x)?;
            check(y)?;
            Ok(x + y)
        };
        add(1)?;
        apply(add, 100)
    }

    // a function that throws as a value
    fn collect(values: &[i32]) -> Result<Vec<i32>, String> {
        values.iter().copied().map(small).collect()
    }

    fn unit_as_value(values: &[i32]) -> usize {
        values.iter().copied().map(check).filter(|r| r.is_err()).count()
    }

    // a panic is not an `Err`
    fn panics(x: i32) -> Result<i32, String> {
        if x == 0 {
            panic!("zero");
        }
        Ok(x)
    }

    // generic errors
    trait Source {
        type Error;
        fn next(&mut self) -> Result<i32, Self::Error>;

        fn sum(&mut self, n: usize) -> Result<i32, Self::Error> {
            let mut sum = 0;
            for _ in 0..n {
                sum += self.next()?;
            }
            Ok(sum)
        }
    }

    struct Never3;
    impl Source for Never3 {
        type Error = std::convert::Infallible;
        fn next(&mut self) -> Result<i32, Self::Error> {
            Ok(3)
        }
    }

    struct UpTo(i32);
    impl Source for UpTo {
        type Error = Failure;
        fn next(&mut self) -> Result<i32, Failure> {
            self.0 += 1;
            if self.0 > 3 { Err(Failure::TooLarge(self.0)) } else { Ok(self.0) }
        }
    }

    fn double<S: Source>(source: &mut S, n: usize) -> Result<i32, S::Error> {
        match source.sum(n) {
            Ok(x) => Ok(x * 2),
            Err(e) => Err(e),
        }
    }

    // the `Ok` type of the trait is `()` in an impl
    trait Visit {
        type Value;
        fn visit(&self, x: i32) -> Result<Self::Value, String>;
    }
    struct Unit;
    impl Visit for Unit {
        type Value = ();
        fn visit(&self, x: i32) -> Result<(), String> {
            check(x)?;
            check(x + 1)
        }
    }
    fn visit<V: Visit>(v: &V, x: i32) -> Result<Option<V::Value>, String> {
        Ok(Some(v.visit(x)?))
    }

    // an arm of the value that calls, and one of the error that does not leave
    fn both_arms(x: i32) -> Result<i32, String> {
        let y = match small(x) {
            Ok(x) if x < 0 => check(-x).map(|()| 7)?,
            Ok(x) => small(x * 2)?,
            Err(e) if e.as_bytes().len() > 9 => return Err(e),
            Err(e) => {
                let len = e.as_bytes().len() as i32;
                if len == 9 { len } else { -len }
            }
        };
        Ok(y + 1)
    }

    fn both_arms_in_loop(values: &[i32]) -> String {
        let mut log = String::new();
        for x in values {
            match check(*x) {
                Ok(()) => {
                    log.push('o');
                    if check(*x * 2).is_err() {
                        continue;
                    }
                    log.push('k');
                }
                Err(e) if e.as_bytes().len() > 9 => break,
                Err(e) => log.push_str(&e),
            }
            log.push(',');
        }
        log
    }

    fn nested_arms(x: i32, y: i32) -> i32 {
        match small(x) {
            Ok(x) => match small(y) {
                Ok(y) => x + matched(y).as_bytes().len() as i32,
                Err(e) => matched(x).as_bytes().len() as i32 - e.as_bytes().len() as i32,
            },
            Err(_) => match small(y) {
                Ok(y) => matched(y).as_bytes().len() as i32,
                Err(_) => 0,
            },
        }
    }

    fn arms_in_condition(a: bool, x: i32) -> bool {
        a && match small(x) {
            Ok(x) => matched(x).as_bytes().len() == 2,
            Err(e) => e.as_bytes().len() == 9,
        }
    }

    fn if_let_chain(x: i32, y: i32) -> i32 {
        let mut result = 0;
        if let Ok(x) = small(x)
            && let Ok(y) = small(y)
            && x < y
        {
            result = y - x;
        }
        if let Some(e) = small(x).err()
            && e.as_bytes().len() == 9
        {
            result -= 1;
        }
        if let Some(x) = small(x).ok() {
            result += x * 100;
        }
        result
    }

    fn labeled(x: i32) -> i32 {
        let y = 'found: {
            if x < 0 {
                break 'found -1;
            }
            for i in 0..10 {
                if i * i >= x {
                    break 'found i;
                }
            }
            match small(x) {
                Ok(_) => 10,
                Err(_) => break 'found 11,
            }
        };
        y * 2
    }

    fn mapped(x: i32) -> Result<String, String> {
        check(x).map(|()| x + 1).map(|x| x.to_string())
    }

    fn mapped_to_failure(x: i32) -> Result<Option<i32>, Failure> {
        Ok(small(x).map(Some)?)
    }

    fn unwrapped(x: i32) -> i32 {
        check(x).err().map_or(0, |e| e.as_bytes().len() as i32) + small(x).unwrap_or(5) + small(x.min(1)).unwrap()
    }

    fn ignored(x: i32) {
        let _ = small(x);
        check(x).ok();
        small(x).ok();
    }

    #[cfg_attr(test, test)]
    pub fn test_both_arms() {
        assert!(both_arms(3) == Ok(7) && both_arms(-3) == Ok(8));
        assert!(both_arms(60) == Err("large 120".to_string()));
        assert!(both_arms(-101) == Err("large 101".to_string()));
        assert!(both_arms(101) == Ok(10) && both_arms(1000) == Err("large 1000".to_string()));
        assert!(both_arms_in_loop(&[1, 101, 60, 2, 1000, 3]) == "ok,large 101,ook,");
        assert!(nested_arms(1, 50) == 6 && nested_arms(10, 101) == -7);
        assert!(nested_arms(101, 50) == 5 && nested_arms(101, 101) == 0);
        assert!(arms_in_condition(true, 10) && !arms_in_condition(true, 1));
        assert!(arms_in_condition(true, 101) && !arms_in_condition(true, 1000) && !arms_in_condition(false, 10));
        assert!(if_let_chain(1, 3) == 102 && if_let_chain(3, 1) == 300 && if_let_chain(1, 101) == 100);
        assert!(if_let_chain(101, 1) == -1 && if_let_chain(1000, 1) == 0);
        assert!(labeled(-5) == -2 && labeled(5) == 6 && labeled(90) == 20 && labeled(101) == 22);
        assert!(mapped(9) == Ok("10".to_string()) && mapped(101).is_err());
        assert!(mapped_to_failure(1) == Ok(Some(1)) && mapped_to_failure(101) == Err(Failure::TooLarge(9)));
        assert!(unwrapped(1) == 2 && unwrapped(101) == 15);
    }

    #[cfg_attr(test, test)]
    pub fn test_question_mark() {
        assert!(parse("7") == Ok(8));
        assert!(parse("x") == Err(Failure::Parse));
        assert!(parse("700") == Err(Failure::TooLarge(9)));
        assert!(map_err_block(5) == Ok(5));
        assert!(map_err_block(500) == Err("block large 500".to_string()));
        assert!(looped(1) == Ok(81) && looped(70) == Err("large 110".to_string()));
        assert!(map_err(5) == Ok(5));
        assert!(map_err(500) == Err(Failure::TooLarge(90)));
        assert!(format!("{}", parse("700").unwrap_err()) == "too large: 9");
        ignored(500);
    }

    #[cfg_attr(test, test)]
    pub fn test_matched() {
        assert!(matched(50) == "fifty" && matched(-1) == "negative");
        assert!(matched(1) == "1" && matched(101) == "large 101");
        assert!(if_let(3) == 3 && if_let(300) == -1);
        assert!(if_let_err(3) == 0 && if_let_err(300) == 9);
        assert!(let_else(3) == 6 && let_else(300) == -2);
        assert!(condition(true, 1) && !condition(true, 101) && !condition(false, 1));
    }

    #[cfg_attr(test, test)]
    pub fn test_nested() {
        assert!(nested(10) == Ok(20) && nested_match(10) == Ok(20));
        assert!(nested(60) == Err("outer large 120".to_string()));
        assert!(nested_match(60) == Err("outer large 120".to_string()));
        assert!(nested(200) == Err("large 200".to_string()));
        assert!(nested_match(200) == Err("large 200".to_string()));
    }

    #[cfg_attr(test, test)]
    pub fn test_result_values() {
        assert!(of_value(holder(1)) == Ok(1));
        assert!(of_value(holder(1000)) == Err(Failure::TooLarge(10)));
        assert!(return_value(1) == Ok(2) && return_value(101) == Err("large 101".to_string()));
        assert!(closures(1) == Ok(101) && closures(101) == Err("large 101".to_string()));
        assert!(collect(&[1, 2]) == Ok(vec![1, 2]));
        assert!(collect(&[1, 200, 300]) == Err("large 200".to_string()));
        assert!(unit_as_value(&[1, 200, 300]) == 2);
        assert!(panics(1).is_ok());
    }

    #[cfg_attr(test, test)]
    pub fn test_generic_errors() {
        assert!(matches!(double(&mut Never3, 2), Ok(12)));
        assert!(double(&mut UpTo(0), 3) == Ok(12));
        assert!(double(&mut UpTo(0), 5) == Err(Failure::TooLarge(4)));
        assert!(visit(&Unit, 1) == Ok(Some(())));
        assert!(visit(&Unit, 100) == Err("large 101".to_string()));
    }
}

/// `r2cs_exception` (r2cs-attrs.toml): an error enum is an exception with the text of `Display`.
mod exception_enum {
    use std::fmt;
    use std::io;

    #[derive(Debug)]
    enum SaveError {
        Io(io::Error),
        Missing { name: String, count: usize },
        Pair(i32, i32),
        Closed,
    }

    impl fmt::Display for SaveError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            use SaveError::*;
            match self {
                Io(e) => fmt::Display::fmt(e, f),
                Missing { name, count: n } => {
                    f.write_str("missing")?;
                    for _ in 0..*n {
                        write!(f, " {name}")?;
                    }
                    Ok(())
                }
                Pair(a, b) => write!(f, "{a}-{b}"),
                Closed => f.write_str("closed"),
            }
        }
    }

    impl std::error::Error for SaveError {}

    impl From<io::Error> for SaveError {
        fn from(e: io::Error) -> Self {
            Self::Io(e)
        }
    }

    fn io_error() -> io::Result<i32> {
        Err(io::Error::new(io::ErrorKind::NotFound, "no file"))
    }

    fn save(x: i32) -> Result<i32, SaveError> {
        match x {
            0 => Ok(io_error()?),
            1 => Err(SaveError::Missing { name: "a".to_string(), count: 2 }),
            2 => Err(SaveError::Pair(x, x + 1)),
            3 => Err(SaveError::Closed),
            _ => Ok(x),
        }
    }

    // the enum as a value
    fn message(x: i32) -> String {
        match save(x) {
            Ok(x) => x.to_string(),
            Err(e) => format!("error: {e}"),
        }
    }

    fn string_error(x: i32) -> Result<i32, String> {
        save(x).map_err(|e| e.to_string())
    }

    #[cfg_attr(test, test)]
    pub fn test_exception_enum() {
        assert!(message(0) == "error: no file");
        assert!(message(1) == "error: missing a a");
        assert!(message(2) == "error: 2-3");
        assert!(message(3) == "error: closed");
        assert!(message(4) == "4");
        assert!(string_error(3) == Err("closed".to_string()));
        assert!(save(3).is_err());
    }

    #[cfg_attr(test, test)]
    pub fn test_io_error_kind() {
        let error = io_error().unwrap_err();
        assert!(error.kind() == io::ErrorKind::NotFound);
        assert!(error.to_string() == "no file");
    }
}

// the methods of `Option` with a closure literal are written as `match`
pub mod option_closures {
    fn check(value: Option<u32>) -> (Option<u32>, u32, bool, bool, Option<u32>, u32) {
        let mut count = 0;
        let mut next = || {
            count += 1;
            count
        };
        let x = 100;
        let result = (
            value.map(|x| x + 1),
            value.map(|y| y * 2).unwrap_or(x),
            value.is_some_and(|x| x > 1),
            value.is_none_or(|x| x > 1),
            value.and_then(|x| if x > 1 { Some(x - 1) } else { None }),
            // the default is evaluated even for `Some`
            value.map_or(next(), |x| x),
        );
        assert!(count == 1);
        result
    }

    #[cfg_attr(test, test)]
    pub fn test_option_closures() {
        assert!(check(Some(5)) == (Some(6), 10, true, true, Some(4), 5));
        assert!(check(Some(1)) == (Some(2), 2, false, false, None, 1));
        assert!(check(None) == (None, 100, false, true, None, 1));
        let pair = Some((1, String::from("a")));
        assert!(pair.as_ref().map(|(n, s)| (*n, s.clone())).unwrap_or((0, String::new())).0 == 1);
        assert!(pair.as_ref().is_some_and(|(_, s)| s == "a"));
        let nested = Some(Some(1));
        assert!(nested.and_then(|inner| inner.map(|n| n + 1)) == Some(2));
    }
}
