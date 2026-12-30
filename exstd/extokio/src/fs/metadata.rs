use excore::convert::AsRef;
use excore::io;
use exstd::fs::Metadata;
use exstd::path::Path;

pub async fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    exstd::fs::metadata(path)
}
