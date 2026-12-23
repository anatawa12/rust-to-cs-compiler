use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

pub async fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let path = path.as_ref().to_path_buf();
    let contents = contents.as_ref().to_vec();
    crate::fs::asyncify(move || exstd::fs::write(path, &contents[..])).await
}
