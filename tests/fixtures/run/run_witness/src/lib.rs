//! Traits of the crate, whose bounds are passed as witnesses in C#.

trait Named {
    fn name(&self) -> u32;
}

trait Show: Named {
    fn show(&self) -> u32;
    fn kind() -> u32;
    fn twice(&self) -> u32 {
        self.show() * 2 + Self::kind() + self.name()
    }
}

struct Apple {
    weight: u32,
}

impl Named for Apple {
    fn name(&self) -> u32 {
        1000
    }
}

impl Show for Apple {
    fn show(&self) -> u32 {
        self.weight
    }
    fn kind() -> u32 {
        1
    }
}

impl Named for u32 {
    fn name(&self) -> u32 {
        2000
    }
}

impl Show for u32 {
    fn show(&self) -> u32 {
        *self + 1
    }
    fn kind() -> u32 {
        2
    }
    fn twice(&self) -> u32 {
        *self * 10
    }
}

struct Pair<T> {
    a: T,
    b: T,
}

impl<T: Named> Named for Pair<T> {
    fn name(&self) -> u32 {
        self.a.name() + self.b.name()
    }
}

impl<T: Show> Show for Pair<T> {
    fn show(&self) -> u32 {
        self.a.show() + self.b.show()
    }
    fn kind() -> u32 {
        T::kind() * 100
    }
}

fn show_twice<T: Show>(value: &T) -> u32 {
    value.twice()
}

fn kind_of<T: Show>() -> u32 {
    T::kind()
}

fn names(value: &impl Named) -> u32 {
    value.name()
}

#[cfg_attr(test, test)]
pub fn test_method_calls() {
    let apple = Apple { weight: 3 };
    assert!(apple.show() == 3);
    assert!(apple.twice() == 3 * 2 + 1 + 1000);
    assert!(5u32.show() == 6);
    assert!(5u32.twice() == 50);
}

#[cfg_attr(test, test)]
pub fn test_generic_functions() {
    let apple = Apple { weight: 3 };
    assert!(show_twice(&apple) == 1007);
    assert!(kind_of::<Apple>() == 1);
    assert!(kind_of::<u32>() == 2);
    assert!(names(&apple) == 1000);
    assert!(names(&7u32) == 2000);
}

#[cfg_attr(test, test)]
pub fn test_generic_impls() {
    let pair = Pair { a: Apple { weight: 3 }, b: Apple { weight: 4 } };
    assert!(pair.show() == 7);
    assert!(kind_of::<Pair<Apple>>() == 100);
    assert!(show_twice(&pair) == 7 * 2 + 100 + 2000);
    let nested = Pair { a: Pair { a: 1u32, b: 2u32 }, b: Pair { a: 3u32, b: 4u32 } };
    assert!(show_twice(&nested) == (2 + 3 + 4 + 5) * 2 + 20000 + 8000);
}

trait Convert<T> {
    fn convert(&self) -> T;
}

impl Convert<u64> for Apple {
    fn convert(&self) -> u64 {
        self.weight as u64 * 10
    }
}

impl Convert<u32> for Apple {
    fn convert(&self) -> u32 {
        self.weight
    }
}

fn convert_sum<T: Convert<u64> + Convert<u32>>(value: &T) -> u64 {
    let a: u64 = value.convert();
    let b: u32 = value.convert();
    a + b as u64
}

#[cfg_attr(test, test)]
pub fn test_trait_arguments() {
    assert!(convert_sum(&Apple { weight: 2 }) == 22);
}

trait Container {
    type Item;
    fn first(&self) -> Self::Item;
}

impl Container for Pair<u32> {
    type Item = u32;
    fn first(&self) -> u32 {
        self.a
    }
}

fn first_shown<C: Container>(c: &C) -> u32
where
    C::Item: Show,
{
    c.first().show()
}

#[cfg_attr(test, test)]
pub fn test_associated_types() {
    assert!(first_shown(&Pair { a: 4u32, b: 5u32 }) == 5);
}

struct Wrapper<T> {
    inner: T,
}

impl<T: Show> Wrapper<T> {
    fn shown(&self) -> u32 {
        self.inner.show()
    }

    fn with<U: Named>(&self, other: &U) -> u32 {
        self.inner.show() + other.name()
    }
}

#[cfg_attr(test, test)]
pub fn test_inherent_impl_bounds() {
    let wrapper = Wrapper { inner: Apple { weight: 9 } };
    assert!(wrapper.shown() == 9);
    assert!(wrapper.with(&1u32) == 2009);
}

trait Visit {
    fn visit<T: Show>(&self, value: &T) -> u32;
}

struct Visitor;

impl Visit for Visitor {
    fn visit<T: Show>(&self, value: &T) -> u32 {
        value.show() + 1
    }
}

fn run_visit<V: Visit>(v: &V) -> u32 {
    v.visit(&Apple { weight: 1 }) + v.visit(&1u32)
}

#[cfg_attr(test, test)]
pub fn test_generic_methods() {
    assert!(run_visit(&Visitor) == 2 + 3);
}

trait Total {
    fn total(self) -> u32;
}

struct Items<I> {
    iter: I,
}

// the witness of this impl has a type parameter for `I::Item`, which is a projection on a
// concrete type at the call site
impl<I: Iterator> Total for Items<I>
where
    I::Item: Show,
{
    fn total(self) -> u32 {
        let mut sum = 0;
        for item in self.iter {
            sum += item.show();
        }
        sum
    }
}

struct Numbers {
    values: Vec<u32>,
}

impl Numbers {
    // the hidden type borrows self and has closures, like PackageCollection::get_all_packages
    fn all(&self) -> impl Iterator<Item = u32> + '_ {
        let first = self.values.iter().map(|x| *x);
        first.chain(self.values.iter().map(|x| x * 10))
    }
}

#[cfg_attr(test, test)]
pub fn test_impl_with_assoc_bound() {
    let items = Items { iter: vec![1u32, 2, 3].into_iter() };
    assert!(items.total() == 2 + 3 + 4);
    // the impl is selected for a type with an opaque type, whose `Item` is normalized
    let numbers = Numbers { values: vec![1, 2] };
    let items = Items { iter: numbers.all().filter(|x| *x != 2) };
    assert!(items.total() == 2 + 11 + 21);
}

// a blanket impl, like `impl<'de, T: Visitor<'de>> Expected for T` of serde
trait Describe {
    fn describe(&self) -> u32;
}

impl<T: Show> Describe for T {
    fn describe(&self) -> u32 {
        self.show() + 100
    }
}

fn describe_twice<T: Describe>(value: &T) -> u32 {
    value.describe() * 2
}

#[cfg_attr(test, test)]
pub fn test_blanket_impl() {
    assert!(Apple { weight: 5 }.describe() == 105);
    assert!(describe_twice(&3u32) == 2 * (4 + 100));
    assert!(describe_twice(&Pair { a: 1u32, b: 2u32 }) == 2 * (Pair { a: 1u32, b: 2u32 }.show() + 100));
}

// a trait object of a trait of the crate, like `&dyn Expected` of serde
trait Expect {
    fn describe_to(&self, out: &mut Vec<String>);
}

impl<T: Show> Expect for T {
    fn describe_to(&self, out: &mut Vec<String>) {
        out.push(format!("show {}", self.show()));
    }
}

impl Expect for &str {
    fn describe_to(&self, out: &mut Vec<String>) {
        out.push(self.to_string());
    }
}

fn report(expected: &dyn Expect) -> String {
    let mut out = Vec::new();
    expected.describe_to(&mut out);
    out.join("")
}

fn generic_report<E: Expect + ?Sized>(expected: &E) -> String {
    let mut out = Vec::new();
    out.push("generic ".to_string());
    expected.describe_to(&mut out);
    out.join("")
}

#[cfg_attr(test, test)]
pub fn test_dyn_trait() {
    assert!(report(&Apple { weight: 5 }) == "show 5");
    assert!(report(&"text") == "text");
    let expected: &dyn Expect = &3u32;
    assert!(generic_report(expected) == "generic show 4");
    let boxed: Box<dyn Expect> = Box::new(Apple { weight: 1 });
    assert!(report(&*boxed) == "show 1");
}

// traits of the same name: the witness structs and type parameters must not collide
pub mod first {
    pub trait Named {
        fn name(&self) -> u32;
    }
}

pub mod second {
    pub trait Named {
        fn name(&self) -> u32;
    }
}

struct BothNamed;

impl first::Named for BothNamed {
    fn name(&self) -> u32 {
        1
    }
}

impl second::Named for BothNamed {
    fn name(&self) -> u32 {
        2
    }
}

fn both_names<T: first::Named + second::Named>(value: &T) -> u32 {
    first::Named::name(value) * 10 + second::Named::name(value)
}

#[cfg_attr(test, test)]
pub fn test_traits_of_the_same_name() {
    assert!(both_names(&BothNamed) == 12);
}

// a trait object of a trait with supertraits, like `dyn Error: Display + Debug`. Both
// supertraits have a method of the same name.
trait Label {
    fn text(&self) -> String;
}

trait Code {
    fn text(&self) -> String;
}

trait Item: Label + Code {
    fn weight(&self) -> u32;
}

impl Label for Apple {
    fn text(&self) -> String {
        "apple".to_string()
    }
}

impl Code for Apple {
    fn text(&self) -> String {
        format!("A{}", self.weight)
    }
}

impl Item for Apple {
    fn weight(&self) -> u32 {
        self.weight
    }
}

fn summary(item: &dyn Item) -> String {
    format!("{}/{}/{}", Label::text(item), Code::text(item), item.weight())
}

fn generic_label<L: Label + ?Sized>(label: &L) -> String {
    label.text()
}

fn label_of(label: &dyn Label) -> String {
    label.text()
}

#[cfg_attr(test, test)]
pub fn test_dyn_supertraits() {
    let boxed: Box<dyn Item> = Box::new(Apple { weight: 7 });
    assert!(summary(&*boxed) == "apple/A7/7");
    // `dyn Item: Label` by the supertrait
    assert!(generic_label(&*boxed) == "apple");
    // upcast to `dyn Label`
    assert!(label_of(&*boxed) == "apple");
}

mod sealed {
    // a marker trait without items: its bounds have no witness, and `usize` implements it
    pub trait Sealed {}
    impl Sealed for usize {}
    impl Sealed for str {}
}

trait Key: sealed::Sealed {
    fn position(&self, names: &[String]) -> Option<usize>;
}

impl Key for usize {
    fn position(&self, names: &[String]) -> Option<usize> {
        if *self < names.len() { Some(*self) } else { None }
    }
}

impl Key for str {
    fn position(&self, names: &[String]) -> Option<usize> {
        names.iter().position(|name| name == self)
    }
}

fn find<K: Key + ?Sized>(names: &[String], key: &K) -> Option<usize> {
    key.position(names)
}

struct Names {
    names: Vec<String>,
}

impl Names {
    // a bound on a concrete type, which names a type parameter
    fn contains<Q>(&self, key: &Q) -> bool
    where
        String: std::borrow::Borrow<Q>,
        Q: ?Sized + PartialEq,
    {
        self.names.iter().any(|name| std::borrow::Borrow::<Q>::borrow(name) == key)
    }
}

// an enum without variants: a type without values
#[allow(dead_code)]
enum Never {}

#[allow(dead_code)]
fn never_name(never: &Never) -> u32 {
    match *never {}
}

#[cfg_attr(test, test)]
pub fn test_sealed_and_concrete_bounds() {
    let names = vec![String::from("a"), String::from("b")];
    assert!(find(&names, &1usize) == Some(1));
    assert!(find(&names, "b") == Some(1));
    assert!(find(&names, "c").is_none());
    let names = Names { names };
    assert!(names.contains("a"));
    assert!(!names.contains("z"));
}

pub trait Produce {
    type Out;
    fn produce(self) -> Self::Out;
}

pub struct Five;

impl Produce for Five {
    type Out = u32;
    fn produce(self) -> u32 {
        5
    }
}

pub trait Consume {
    // a default method whose types are normalized by the bound of its own parameter
    // (`P::Out` is `u32`): the witness of an impl that does not override it forwards it
    fn consume<P: Produce<Out = u32>>(&self, p: P) -> P::Out {
        p.produce() + 1
    }
}

pub struct Consumer;

impl Consume for Consumer {}

#[cfg_attr(test, test)]
pub fn test_forwarded_default_with_assoc_binding() {
    assert!(Consumer.consume(Five) == 6);
}

// an impl for `HashMap<K, V, S>` of any hasher (as serde_core's `Deserialize`): C# has no `S`, which
// is `RandomState` in the impl, also in the types (`MapBuilder<S>`) and witnesses of its bodies
pub mod hasher_param {
    use std::collections::HashMap;
    use std::hash::BuildHasher;
    use std::marker::PhantomData;

    pub trait FromPairs {
        fn from_pairs(pairs: Vec<(String, i32)>) -> Self;
    }

    struct MapBuilder<S> {
        hasher: PhantomData<S>,
    }

    impl<S: BuildHasher + Default> MapBuilder<S> {
        fn build(&self, pairs: Vec<(String, i32)>) -> HashMap<String, i32, S> {
            let hasher = S::default();
            assert!(hasher.hash_one(1) == hasher.hash_one(1));
            let mut map = HashMap::with_capacity_and_hasher(pairs.len(), hasher);
            map.extend(pairs);
            map
        }
    }

    impl<S: BuildHasher + Default> FromPairs for HashMap<String, i32, S> {
        fn from_pairs(pairs: Vec<(String, i32)>) -> Self {
            let builder = MapBuilder::<S> { hasher: PhantomData };
            builder.build(pairs)
        }
    }

    #[cfg_attr(test, test)]
    pub fn test_hasher_param() {
        let map: HashMap<String, i32> = FromPairs::from_pairs(vec![("a".to_string(), 1), ("b".to_string(), 2)]);
        assert!(map.len() == 2);
        assert!(map["b"] == 2);
        let empty: HashMap<String, i32> = HashMap::with_hasher(Default::default());
        assert!(empty.is_empty());
    }
}
