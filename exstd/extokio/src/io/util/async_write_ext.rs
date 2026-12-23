use crate::io::AsyncWrite;
use excore::io;

#[allow(async_fn_in_trait)]
pub trait AsyncWriteExt: AsyncWrite {
    async fn write_all(&mut self, src: &[u8]) -> io::Result<()> {
        self.r2cs_write_all(src).await
    }

    async fn flush(&mut self) -> io::Result<()> {
        self.r2cs_flush().await
    }
}

impl<W: AsyncWrite + ?Sized> AsyncWriteExt for W {}
