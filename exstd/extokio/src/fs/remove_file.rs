use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    exstd::fs::remove_file(path)
}
