use excore::convert::AsRef;
use excore::io;
use exstd::fs::Metadata;
use exstd::path::Path;

pub async fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    let path = path.as_ref().to_path_buf();
    crate::fs::asyncify(move || exstd::fs::metadata(path)).await
}
