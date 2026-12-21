// the same modules as std: `DefaultHasher` and `RandomState` are defined in `hash::random`
mod random;

pub use self::random::{DefaultHasher, RandomState};
