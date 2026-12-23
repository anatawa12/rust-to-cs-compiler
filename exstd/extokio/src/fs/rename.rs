use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    let from = from.as_ref().to_path_buf();
    let to = to.as_ref().to_path_buf();
    crate::fs::asyncify(move || exstd::fs::rename(from, to)).await
}
