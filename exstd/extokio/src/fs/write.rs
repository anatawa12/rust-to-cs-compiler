use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    exstd::fs::write(path, contents)
}
