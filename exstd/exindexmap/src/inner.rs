//! The entries of a map, as `indexmap::inner` (`OccupiedEntry` and `VacantEntry` are defined in
//! `inner::entry`, re-exported by `map`).

mod entry;

pub use entry::{OccupiedEntry, VacantEntry};
