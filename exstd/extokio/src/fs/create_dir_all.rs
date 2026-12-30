use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    exstd::fs::create_dir_all(path)
}
