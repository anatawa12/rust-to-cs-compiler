//! Errors in the Rust code that the transpiler cannot convert, reported in a stable format.
//!
//! ```text
//! error[r2cs_unsupported_xxx]: message
//!   --> path/to/file.rs:LINE:COL
//! ```
//!
//! The id is also the `r2cs_unsupported_*` name written into the C# output at the place, so the C#
//! build fails there. `tests/ui.rs` matches these lines with the `//~ ERROR id` annotations.

use std::fmt::Display;

pub fn error(id: &str, message: impl Display, location: impl Display) {
    eprintln!("error[{id}]: {message}\n  --> {location}");
}
