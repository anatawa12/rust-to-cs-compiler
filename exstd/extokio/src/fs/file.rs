use crate::fs::OpenOptions;
use crate::io::AsyncWrite;
use excore::convert::AsRef;
use excore::io;
use exstd::path::Path;

/// The `FileStream` of std::fs::File. Its operations run here, as those of std::fs (see fs::asyncify)
#[cfg_attr(r2cs, r2cs_cs_type = "System.IO.FileStream", r2cs_disposable)]
pub struct File {
    _private: (),
}

impl File {
    pub async fn open(path: impl AsRef<Path>) -> io::Result<File> {
        OpenOptions::new().read(true).open(path).await
    }

    pub async fn create(path: impl AsRef<Path>) -> io::Result<File> {
        OpenOptions::new().write(true).create(true).truncate(true).open(path).await
    }

    pub async fn create_new<P: AsRef<Path>>(path: P) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).create_new(true).open(path).await
    }

    #[cfg_attr(r2cs, r2cs_cs = "{std}")]
    pub fn from_std(std: exstd::fs::File) -> File {
        let _ = std;
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.RustTask.Ready(r2CsRuntime.IoTasks.Try(() => {self}.Flush(true)))"
    )]
    pub async fn sync_data(&self) -> io::Result<()> {
        unimplemented!()
    }
}

impl AsyncWrite for File {
    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.RustTask.Ready(r2CsRuntime.IoTasks.Try(() => {{ var bytes = {src}.ToArray(); {self}.Write(bytes, 0, bytes.Length); }}))"
    )]
    async fn r2cs_write_all(&mut self, src: &[u8]) -> io::Result<()> {
        let _ = src;
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.RustTask.Ready(r2CsRuntime.IoTasks.Try(() => {self}.Flush()))")]
    async fn r2cs_flush(&mut self) -> io::Result<()> {
        unimplemented!()
    }
}
