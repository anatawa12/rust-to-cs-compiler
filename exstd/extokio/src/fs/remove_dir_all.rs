use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let path = path.as_ref().to_path_buf();
    crate::fs::asyncify(move || exstd::fs::remove_dir_all(path)).await
}
