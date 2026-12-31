use crate::option::Option::{self, None, Some};

pub trait PartialEq<Rhs = Self>
where
    Rhs: ?Sized,
{
    fn eq(&self, other: &Rhs) -> bool;

    fn ne(&self, other: &Rhs) -> bool {
        !self.eq(other)
    }
}

pub trait Eq: PartialEq<Self> {
    // an implementation detail of `#[derive(Eq)]` of the real core: private API, but stable
    #[doc(hidden)]
    fn assert_receiver_is_total_eq(&self) {}
}

pub trait PartialOrd<Rhs = Self>: PartialEq<Rhs>
where
    Rhs: ?Sized,
{
    fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;

    fn lt(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Less))
    }

    fn le(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Less | Ordering::Equal))
    }

    fn gt(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Greater))
    }

    fn ge(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Greater | Ordering::Equal))
    }
}

pub fn min<T: Ord>(v1: T, v2: T) -> T {
    Ord::min(v1, v2)
}

pub fn max<T: Ord>(v1: T, v2: T) -> T {
    Ord::max(v1, v2)
}

pub trait Ord: Eq + PartialOrd<Self> {
    fn cmp(&self, other: &Self) -> Ordering;

    fn max(self, other: Self) -> Self
    where
        Self: Sized,
    {
        if other.lt(&self) { self } else { other }
    }

    fn min(self, other: Self) -> Self
    where
        Self: Sized,
    {
        if other.lt(&self) { other } else { self }
    }

    fn clamp(self, min: Self, max: Self) -> Self
    where
        Self: Sized,
    {
        assert!(min.le(&max));
        if self.lt(&min) {
            min
        } else if self.gt(&max) {
            max
        } else {
            self
        }
    }
}

// PartialEq and Eq are not derived: the derive implements the traits of the real core, not these
#[derive(Copy, Debug)]
#[cfg_attr(r2cs, r2cs_cs_type = "int")]
pub enum Ordering {
    #[cfg_attr(r2cs, r2cs_cs = "-1", r2cs_cs_type = "-1")]
    Less,
    #[cfg_attr(r2cs, r2cs_cs = "0", r2cs_cs_type = "0")]
    Equal,
    #[cfg_attr(r2cs, r2cs_cs = "1", r2cs_cs_type = "1")]
    Greater,
}

impl Ordering {
    pub fn is_eq(self) -> bool {
        matches!(self, Ordering::Equal)
    }

    pub fn is_ne(self) -> bool {
        !self.is_eq()
    }

    pub fn is_lt(self) -> bool {
        matches!(self, Ordering::Less)
    }

    pub fn is_gt(self) -> bool {
        matches!(self, Ordering::Greater)
    }

    pub fn is_le(self) -> bool {
        matches!(self, Ordering::Less | Ordering::Equal)
    }

    pub fn is_ge(self) -> bool {
        matches!(self, Ordering::Greater | Ordering::Equal)
    }

    pub fn reverse(self) -> Ordering {
        match self {
            Ordering::Less => Ordering::Greater,
            Ordering::Equal => Ordering::Equal,
            Ordering::Greater => Ordering::Less,
        }
    }

    pub fn then(self, other: Ordering) -> Ordering {
        match self {
            Ordering::Equal => other,
            _ => self,
        }
    }

    pub fn then_with(self, f: impl FnOnce() -> Ordering) -> Ordering {
        match self {
            Ordering::Equal => f(),
            _ => self,
        }
    }
}

impl Clone for Ordering {
    fn clone(&self) -> Self {
        *self
    }
}

impl PartialEq for Ordering {
    fn eq(&self, other: &Ordering) -> bool {
        self.as_i8() == other.as_i8()
    }
}

impl Eq for Ordering {}

impl PartialOrd for Ordering {
    fn partial_cmp(&self, other: &Ordering) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ordering {
    fn cmp(&self, other: &Ordering) -> Ordering {
        let (lhs, rhs) = (self.as_i8(), other.as_i8());
        if lhs < rhs {
            Ordering::Less
        } else if lhs > rhs {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
}

impl Ordering {
    fn as_i8(self) -> i8 {
        match self {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }
}

// the module of the impls in core
mod impls {
    use super::Ordering;
    use crate::option::Option::{self, Some};

    macro_rules! partial_eq_impl {
        ($($t:ty)*) => {
            $(
                impl super::PartialEq for $t {
                    fn eq(&self, other: &Self) -> bool {
                        *self == *other
                    }
                }
            )*
        }
    }

    macro_rules! eq_impl {
        ($($t:ty)*) => {
            $(
                impl super::Eq for $t {}
            )*
        }
    }

    macro_rules! partial_ord_impl {
        ($($t:ty)*) => {
            $(
                impl super::PartialOrd for $t {
                    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                        if *self < *other {
                            Some(Ordering::Less)
                        } else if *self > *other {
                            Some(Ordering::Greater)
                        } else if *self == *other {
                            Some(Ordering::Equal)
                        } else {
                            Option::None
                        }
                    }
                }
            )*
        }
    }

    macro_rules! ord_impl {
        ($($t:ty)*) => {
            $(
                impl super::Ord for $t {
                    fn cmp(&self, other: &Self) -> Ordering {
                        if *self < *other {
                            Ordering::Less
                        } else if *self > *other {
                            Ordering::Greater
                        } else {
                            Ordering::Equal
                        }
                    }
                }
            )*
        }
    }

    partial_eq_impl! {
        usize u8 u16 u32 u64
        isize i8 i16 i32 i64
        f32 f64
        bool char
    }

    eq_impl! {
        usize u8 u16 u32 u64
        isize i8 i16 i32 i64
        bool char
    }

    partial_ord_impl! {
        usize u8 u16 u32 u64
        isize i8 i16 i32 i64
        f32 f64
    }

    ord_impl! {
        usize u8 u16 u32 u64
        isize i8 i16 i32 i64
    }

    // C# bool and Rune do not have `<`: compared by `CompareTo`
    macro_rules! ord_impl_native {
        ($($t:ty => $cmp:ident),*) => {
            $(
                impl super::PartialOrd for $t {
                    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                        Some(super::Ord::cmp(self, other))
                    }
                }

                impl super::Ord for $t {
                    fn cmp(&self, other: &Self) -> Ordering {
                        let order = $cmp(*self, *other);
                        if order < 0 {
                            Ordering::Less
                        } else if order > 0 {
                            Ordering::Greater
                        } else {
                            Ordering::Equal
                        }
                    }
                }
            )*
        }
    }

    ord_impl_native! { bool => bool_cmp, char => char_cmp, i128 => i128_cmp, u128 => u128_cmp }

    // the C# I128 / U128 have no operators: compared by the hand-written functions, as `==` and `<`
    // on them would call these impls
    macro_rules! eq_impl_native {
        ($($t:ty => $cmp:ident),*) => {
            $(
                impl super::PartialEq for $t {
                    fn eq(&self, other: &Self) -> bool {
                        $cmp(*self, *other) == 0
                    }
                }

                impl super::Eq for $t {}
            )*
        }
    }

    eq_impl_native! { i128 => i128_cmp, u128 => u128_cmp }

    #[cfg_attr(r2cs, r2cs_native)]
    fn i128_cmp(_a: i128, _b: i128) -> i32 {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn u128_cmp(_a: u128, _b: u128) -> i32 {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn bool_cmp(_a: bool, _b: bool) -> i32 {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn char_cmp(_a: char, _b: char) -> i32 {
        unimplemented!()
    }

    impl super::PartialEq for () {
        fn eq(&self, _other: &()) -> bool {
            true
        }
    }

    impl super::Eq for () {}

    impl super::PartialOrd for () {
        fn partial_cmp(&self, _other: &()) -> Option<Ordering> {
            Some(Ordering::Equal)
        }
    }

    // TODO: `impl Ord for ()`: `max` and the others returning `()` are void in C#, which the
    //  interface does not allow

    // TODO: the impls for `!`: a method returning `!` is void in C#

    // the references are the values in C#
    impl<A: ?Sized, B: ?Sized> super::PartialEq<&B> for &A
    where
        A: super::PartialEq<B>,
    {
        fn eq(&self, other: &&B) -> bool {
            A::eq(*self, *other)
        }
    }

    impl<A: ?Sized, B: ?Sized> super::PartialOrd<&B> for &A
    where
        A: super::PartialOrd<B>,
    {
        fn partial_cmp(&self, other: &&B) -> Option<Ordering> {
            A::partial_cmp(*self, *other)
        }
    }

    impl<A: ?Sized> super::Ord for &A
    where
        A: super::Ord,
    {
        fn cmp(&self, other: &Self) -> Ordering {
            A::cmp(*self, *other)
        }
    }

    impl<A: ?Sized> super::Eq for &A where A: super::Eq {}

    impl<A: ?Sized, B: ?Sized> super::PartialEq<&mut B> for &mut A
    where
        A: super::PartialEq<B>,
    {
        fn eq(&self, other: &&mut B) -> bool {
            A::eq(*self, *other)
        }
    }

    impl<A: ?Sized, B: ?Sized> super::PartialEq<&mut B> for &A
    where
        A: super::PartialEq<B>,
    {
        fn eq(&self, other: &&mut B) -> bool {
            A::eq(*self, *other)
        }
    }

    impl<A: ?Sized, B: ?Sized> super::PartialEq<&B> for &mut A
    where
        A: super::PartialEq<B>,
    {
        fn eq(&self, other: &&B) -> bool {
            A::eq(*self, *other)
        }
    }
}

// derive(PartialEq, Eq, Debug, Copy, Clone, Default, Hash) in the real core: written out, as
// excore's derives implement the real core's traits
pub struct Reverse<T>(pub T);

impl<T: PartialEq> PartialEq for Reverse<T> {
    fn eq(&self, other: &Reverse<T>) -> bool {
        self.0.eq(&other.0)
    }
}

impl<T: Eq> Eq for Reverse<T> {}

impl<T: PartialOrd> PartialOrd for Reverse<T> {
    fn partial_cmp(&self, other: &Reverse<T>) -> Option<Ordering> {
        other.0.partial_cmp(&self.0)
    }

    fn lt(&self, other: &Self) -> bool {
        other.0.lt(&self.0)
    }

    fn le(&self, other: &Self) -> bool {
        other.0.le(&self.0)
    }

    fn gt(&self, other: &Self) -> bool {
        other.0.gt(&self.0)
    }

    fn ge(&self, other: &Self) -> bool {
        other.0.ge(&self.0)
    }
}

impl<T: Ord> Ord for Reverse<T> {
    fn cmp(&self, other: &Reverse<T>) -> Ordering {
        other.0.cmp(&self.0)
    }
}

impl<T: crate::clone::Clone> crate::clone::Clone for Reverse<T> {
    fn clone(&self) -> Reverse<T> {
        Reverse(self.0.clone())
    }
}

impl<T: crate::fmt::Debug> crate::fmt::Debug for Reverse<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.write_str("Reverse(")?;
        self.0.fmt(f)?;
        f.write_str(")")
    }
}

impl<T: crate::default::Default> crate::default::Default for Reverse<T> {
    fn default() -> Reverse<T> {
        Reverse(T::default())
    }
}

impl<T: crate::hash::Hash> crate::hash::Hash for Reverse<T> {
    fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state)
    }
}
