//! Only `Error`: the deserializers of serde (`StrDeserializer`, `MapDeserializer`, ...) are not
//! used yet.
use crate::de;
use crate::ser;
use std::error;
use std::fmt::{self, Display};

#[derive(Clone, PartialEq)]
pub struct Error {
    err: ErrorImpl,
}

type ErrorImpl = Box<str>;

impl de::Error for Error {
    fn custom<T>(msg: T) -> Self
    where
        T: Display,
    {
        Error {
            err: msg.to_string().into_boxed_str(),
        }
    }
}

impl ser::Error for Error {
    fn custom<T>(msg: T) -> Self
    where
        T: Display,
    {
        de::Error::custom(msg)
    }
}

impl Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.err)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "Error({:?})", self.err)
    }
}

impl error::Error for Error {}
