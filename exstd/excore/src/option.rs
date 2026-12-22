#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Option<T> {
    Some(T),
    None,
}

// Those are fake impl
impl<T> Option<T> {
    pub fn as_mut(self) -> Option<T> {
        self
    }

    pub fn as_ref(self) -> Option<T> {
        self
    }

    /// `Option<&T>::cloned`, with the bound of core (the references are erased in C#)
    pub fn cloned(self) -> Option<T>
    where
        T: Clone,
    {
        match self {
            Option::Some(value) => Option::Some(value.clone()),
            Option::None => Option::None,
        }
    }
}

impl<T> Option<T> {
    pub fn as_deref(&self) -> Option<&T::Target>
    where
        T: crate::ops::deref::Deref,
    {
        match self {
            Option::Some(value) => Option::Some(value.deref()),
            Option::None => Option::None,
        }
    }
}

impl<T> Option<T> {
    pub fn take(&mut self) -> Option<T> {
        core::mem::replace(self, Option::None)
    }

    pub fn get_or_insert_with<F: FnOnce() -> T>(&mut self, f: F) -> &mut T {
        if let Option::None = self {
            *self = Option::Some(f());
        }
        match self {
            Option::Some(value) => value,
            Option::None => unreachable!(),
        }
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Option::None)
    }

    pub fn is_some(&self) -> bool {
        matches!(self, Option::Some(_))
    }

    pub fn unwrap(self) -> T {
        match self {
            Option::Some(value) => value,
            Option::None => panic!("called `Option::unwrap()` on a `None` value"),
        }
    }

    pub fn expect(self, msg: &str) -> T {
        match self {
            Option::Some(value) => value,
            Option::None => panic!("{}", msg),
        }
    }

    pub fn unwrap_or(self, or: T) -> T {
        match self {
            Option::Some(value) => value,
            Option::None => or,
        }
    }

    pub fn unwrap_or_default(self) -> T
    where
        T: crate::default::Default,
    {
        match self {
            Option::Some(v) => v,
            Option::None => T::default(),
        }
    }

    pub fn unwrap_or_else(self, or: impl FnOnce() -> T) -> T {
        match self {
            Option::Some(value) => value,
            Option::None => or(),
        }
    }

    pub fn ok_or<E>(self, err: E) -> Result<T, E> {
        match self {
            Option::Some(value) => Ok(value),
            Option::None => Err(err),
        }
    }

    pub fn ok_or_else<E>(self, err: impl FnOnce() -> E) -> Result<T, E> {
        match self {
            Option::Some(value) => Ok(value),
            Option::None => Err(err()),
        }
    }

    pub fn and_then<U>(self, f: impl FnOnce(T) -> Option<U>) -> Option<U> {
        match self {
            Option::Some(value) => f(value),
            Option::None => Option::None,
        }
    }

    pub fn map_or<U>(self, default: U, f: impl FnOnce(T) -> U) -> U {
        match self {
            Option::Some(value) => f(value),
            Option::None => default,
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Option<U> {
        match self {
            Option::Some(value) => Option::Some(f(value)),
            Option::None => Option::None,
        }
    }

    pub fn or(self, other: Option<T>) -> Option<T> {
        match self {
            Option::Some(value) => Option::Some(value),
            Option::None => other,
        }
    }

    pub fn or_else(self, other: impl FnOnce() -> Option<T>) -> Option<T> {
        match self {
            Option::Some(value) => Option::Some(value),
            Option::None => other(),
        }
    }

    pub fn and<U>(self, other: Option<U>) -> Option<U> {
        match self {
            Option::None => Option::None,
            Option::Some(_) => other,
        }
    }

    pub fn filter(self, f: impl FnOnce(&T) -> bool) -> Option<T> {
        match self {
            Option::Some(value) if f(&value) => Option::Some(value),
            _ => Option::None,
        }
    }

    pub fn is_some_and(self, f: impl FnOnce(T) -> bool) -> bool {
        match self {
            Option::Some(value) => f(value),
            Option::None => false,
        }
    }

    pub fn is_none_or(self, f: impl FnOnce(T) -> bool) -> bool {
        match self {
            Option::Some(value) => f(value),
            Option::None => true,
        }
    }
}

impl<T, E> Option<crate::result::Result<T, E>> {
    pub fn transpose(self) -> crate::result::Result<Option<T>, E> {
        match self {
            Option::Some(crate::result::Result::Ok(value)) => crate::result::Result::Ok(Option::Some(value)),
            Option::Some(crate::result::Result::Err(error)) => crate::result::Result::Err(error),
            Option::None => crate::result::Result::Ok(Option::None),
        }
    }
}

impl<T> Option<Option<T>> {
    pub fn flatten(self) -> Option<T> {
        match self {
            Option::Some(inner) => inner,
            Option::None => Option::None,
        }
    }
}

#[allow(clippy::derivable_impls)]
impl<T> crate::default::Default for Option<T> {
    fn default() -> Self {
        Option::None
    }
}

// collects the `Some` values until the first `None`; the iterator adapter is hand-written
// (`Core/CollectImpls.cs`)
#[cfg_attr(r2cs, r2cs_native)]
impl<T, V: crate::iter::traits::collect::FromIterator<T>>
    crate::iter::traits::collect::FromIterator<Option<T>> for Option<V>
{
    fn from_iter<I: IntoIterator<Item = Option<T>>>(_iter: I) -> Option<V> {
        Option::None
    }
}

// `None` is less than `Some`, as the derive of the real `Option` (whose variants are in that order).
// The traits of the real core, as the derives of `PartialEq` and `Eq` above implement
impl<T: core::cmp::PartialOrd> core::cmp::PartialOrd for Option<T> {
    fn partial_cmp(&self, other: &Option<T>) -> core::option::Option<core::cmp::Ordering> {
        match (self, other) {
            (Option::Some(a), Option::Some(b)) => core::cmp::PartialOrd::partial_cmp(a, b),
            (Option::Some(_), Option::None) => core::option::Option::Some(core::cmp::Ordering::Greater),
            (Option::None, Option::Some(_)) => core::option::Option::Some(core::cmp::Ordering::Less),
            (Option::None, Option::None) => core::option::Option::Some(core::cmp::Ordering::Equal),
        }
    }
}

impl<T: core::cmp::Ord> core::cmp::Ord for Option<T> {
    fn cmp(&self, other: &Option<T>) -> core::cmp::Ordering {
        match (self, other) {
            (Option::Some(a), Option::Some(b)) => core::cmp::Ord::cmp(a, b),
            (Option::Some(_), Option::None) => core::cmp::Ordering::Greater,
            (Option::None, Option::Some(_)) => core::cmp::Ordering::Less,
            (Option::None, Option::None) => core::cmp::Ordering::Equal,
        }
    }
}
