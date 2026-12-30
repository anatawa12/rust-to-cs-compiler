//! The operations run here (not on the thread pool, as tokio does): a task is complete when it is
//! awaited, which PostProcess folds (see FoldCompletedAwaits.cs).

mod create_dir_all;
mod file;
mod metadata;
mod open_options;
mod read_dir;
mod remove_dir;
mod remove_dir_all;
mod remove_file;
mod rename;
mod write;

pub use create_dir_all::create_dir_all;
pub use file::File;
pub use metadata::metadata;
pub use open_options::OpenOptions;
pub use read_dir::{ReadDir, read_dir};
pub use remove_dir::remove_dir;
pub use remove_dir_all::remove_dir_all;
pub use remove_file::remove_file;
pub use rename::rename;
pub use write::write;
