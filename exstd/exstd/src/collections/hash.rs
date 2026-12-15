//! `HashMap` and `HashSet`: thin wrappers over `IndexMap`.
//!
//! Iteration order is the insertion order (as long as nothing is removed), which is
//! one of the orders std allows.

pub mod map;
pub mod set;
