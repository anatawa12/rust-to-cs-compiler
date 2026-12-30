use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    exstd::fs::rename(from, to)
}
