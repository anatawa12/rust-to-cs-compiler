//! Errors in the Rust code that the transpiler cannot convert, reported in a stable format.
//!
//! ```text
//! error[r2cs_unsupported_xxx]: message
//!   --> path/to/file.rs:LINE:COL
//! ```
//!
//! The id is also the `r2cs_unsupported_*` name written into the C# output at the place, so the C#
//! build fails there. `tests/ui.rs` matches these lines with the `//~ ERROR id` annotations.
//! The transpiler still writes the whole output, and exits with 1 if it reported any error.

use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};

static ERRORS: AtomicUsize = AtomicUsize::new(0);

pub fn error(id: &str, message: impl Display, location: impl Display) {
    ERRORS.fetch_add(1, Ordering::Relaxed);
    eprintln!("error[{id}]: {message}\n  --> {location}");
}

/// The number of errors reported so far.
pub fn error_count() -> usize {
    ERRORS.load(Ordering::Relaxed)
}
