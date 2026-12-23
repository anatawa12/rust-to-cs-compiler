pub mod error;
pub mod impls;
pub mod io_slice;
pub mod seek;
pub mod write;

pub use error::{Error, ErrorKind};
pub use io_slice::IoSlice;
pub use seek::SeekFrom;
pub use write::Write;

pub type Result<T> = core::result::Result<T, Error>;
