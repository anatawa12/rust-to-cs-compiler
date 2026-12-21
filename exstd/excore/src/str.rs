use crate::default::Default;

impl Default for &str {
    fn default() -> Self {
        ""
    }
}

// the module of the impls in core
pub mod traits {
    use crate::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
    use crate::option::Option::{self, Some};
    use crate::result::Result;

    pub trait FromStr: Sized {
        type Err;
        fn from_str(s: &str) -> Result<Self, Self::Err>;
    }

    impl PartialEq for str {
        fn eq(&self, other: &str) -> bool {
            str_eq(self, other)
        }
    }

    impl Eq for str {}

    impl PartialOrd for str {
        fn partial_cmp(&self, other: &str) -> Option<Ordering> {
            Some(Ord::cmp(self, other))
        }
    }

    impl Ord for str {
        fn cmp(&self, other: &str) -> Ordering {
            let order = str_cmp(self, other);
            if order < 0 {
                Ordering::Less
            } else if order > 0 {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        }
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn str_eq(_a: &str, _b: &str) -> bool {
        unimplemented!()
    }

    /// The order of the bytes: negative, zero or positive.
    #[cfg_attr(r2cs, r2cs_native)]
    fn str_cmp(_a: &str, _b: &str) -> i32 {
        unimplemented!()
    }
}

impl crate::convert::AsRef<[u8]> for str {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}
