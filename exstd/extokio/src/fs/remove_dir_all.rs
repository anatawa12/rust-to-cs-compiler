use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    exstd::fs::remove_dir_all(path)
}
