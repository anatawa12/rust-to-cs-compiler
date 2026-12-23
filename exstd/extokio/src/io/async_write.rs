use excore::io;

/// Instead of the poll methods of tokio, the operations of AsyncWriteExt
pub trait AsyncWrite {
    #[doc(hidden)]
    #[allow(async_fn_in_trait)]
    async fn r2cs_write_all(&mut self, src: &[u8]) -> io::Result<()>;

    #[doc(hidden)]
    #[allow(async_fn_in_trait)]
    async fn r2cs_flush(&mut self) -> io::Result<()>;
}
