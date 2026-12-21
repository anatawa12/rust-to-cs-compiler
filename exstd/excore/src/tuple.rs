//! The impls of the comparison traits and `Default` for tuples. The type parameters are named like those of
//! `tuple_impls!` of the real core (`(U, T)` for a pair), so the witnesses get the same names.

use crate::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
use crate::default::Default;
use crate::option::Option::{self, Some};

macro_rules! tuple_impls {
    ($( ($($T:ident $i:tt),+) )+) => {
        $(
            impl<$($T: PartialEq),+> PartialEq for ($($T,)+) {
                fn eq(&self, other: &Self) -> bool {
                    $( PartialEq::eq(&self.$i, &other.$i) )&&+
                }
            }

            impl<$($T: Eq),+> Eq for ($($T,)+) {}

            impl<$($T: PartialOrd),+> PartialOrd for ($($T,)+) {
                fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                    $(
                        match PartialOrd::partial_cmp(&self.$i, &other.$i) {
                            Some(Ordering::Equal) => {}
                            ordering => return ordering,
                        }
                    )+
                    Some(Ordering::Equal)
                }
            }

            impl<$($T: Default),+> Default for ($($T,)+) {
                fn default() -> ($($T,)+) {
                    ($($T::default(),)+)
                }
            }

            impl<$($T: Ord),+> Ord for ($($T,)+) {
                fn cmp(&self, other: &Self) -> Ordering {
                    $(
                        match Ord::cmp(&self.$i, &other.$i) {
                            Ordering::Equal => {}
                            ordering => return ordering,
                        }
                    )+
                    Ordering::Equal
                }
            }
        )+
    };
}

tuple_impls! {
    (T 0)
    (U 0, T 1)
    (V 0, U 1, T 2)
    (W 0, V 1, U 2, T 3)
    (X 0, W 1, V 2, U 3, T 4)
    (Y 0, X 1, W 2, V 3, U 4, T 5)
    (Z 0, Y 1, X 2, W 3, V 4, U 5, T 6)
    (A 0, Z 1, Y 2, X 3, W 4, V 5, U 6, T 7)
    (B 0, A 1, Z 2, Y 3, X 4, W 5, V 6, U 7, T 8)
    (C 0, B 1, A 2, Z 3, Y 4, X 5, W 6, V 7, U 8, T 9)
    (D 0, C 1, B 2, A 3, Z 4, Y 5, X 6, W 7, V 8, U 9, T 10)
    (E 0, D 1, C 2, B 3, A 4, Z 5, Y 6, X 7, W 8, V 9, U 10, T 11)
}
