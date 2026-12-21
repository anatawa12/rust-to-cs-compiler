// the module of the impls in alloc
use crate::string::String;
use excore::borrow::Borrow;

impl Borrow<str> for String {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

