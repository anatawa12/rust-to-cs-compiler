use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

/// The entries, read at once by DirectoryInfo.GetFileSystemInfos (unlike tokio)
#[cfg_attr(r2cs, r2cs_cs_type = "System.IO.FileSystemInfo[]")]
pub struct ReadDir {
    _private: (),
}

pub async fn read_dir(path: impl AsRef<Path>) -> io::Result<ReadDir> {
    let path = path.as_ref().to_path_buf();
    crate::fs::asyncify(move || read_dir_blocking(&path.to_string_lossy())).await
}

#[cfg_attr(
    r2cs,
    r2cs_cs = "r2CsRuntime.IoTasks.Try(() => new System.IO.DirectoryInfo({path}.ToString()).GetFileSystemInfos())"
)]
fn read_dir_blocking(path: &str) -> io::Result<ReadDir> {
    let _ = path;
    unimplemented!()
}
