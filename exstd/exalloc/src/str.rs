// the module of the impls in alloc
use crate::string::String;
use excore::borrow::Borrow;

impl Borrow<str> for String {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}


impl crate::borrow::ToOwned for str {
    type Owned = String;

    fn to_owned(&self) -> String {
        String::from(self)
    }
}
