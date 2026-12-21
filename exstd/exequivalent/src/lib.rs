//! `equivalent` crate for the C# runtime, the same as the real one (which indexmap uses for the
//! bounds of the keys). It is an ex crate only because it must use excore's `Borrow`.
#![cfg_attr(r2cs, r2cs_name_override = "crt_Equivalent")]
#![no_std]

use core::cmp::Ordering;
use excore::borrow::Borrow;

pub trait Equivalent<K: ?Sized> {
    fn equivalent(&self, key: &K) -> bool;
}

impl<Q: ?Sized, K: ?Sized> Equivalent<K> for Q
where
    Q: Eq,
    K: Borrow<Q>,
{
    fn equivalent(&self, key: &K) -> bool {
        PartialEq::eq(self, key.borrow())
    }
}

pub trait Comparable<K: ?Sized>: Equivalent<K> {
    fn compare(&self, key: &K) -> Ordering;
}

impl<Q: ?Sized, K: ?Sized> Comparable<K> for Q
where
    Q: Ord,
    K: Borrow<Q>,
{
    fn compare(&self, key: &K) -> Ordering {
        Ord::cmp(self, key.borrow())
    }
}
