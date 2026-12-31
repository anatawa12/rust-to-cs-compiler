use crate::io::{Error, ErrorKind, IoSlice, Result};
use std::fmt;

// is_write_vectored and write_all_vectored are omitted: unstable, and not used
pub trait Write {
    fn write(&mut self, buf: &[u8]) -> Result<usize>;

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
        let mut i = 0;
        while i < bufs.len() {
            if !bufs[i].is_empty() {
                return self.write(&bufs[i]);
            }
            i += 1;
        }
        self.write(&[])
    }

    fn flush(&mut self) -> Result<()>;

    // C# cannot take the rest of a slice: the writers there (`Vec<u8>`) write all of it at once
    #[cfg(all(r2cs, r2cs_cs_lists))]
    fn write_all(&mut self, buf: &[u8]) -> Result<()> {
        if self.write(buf)? != buf.len() {
            return Err(Error::new(ErrorKind::WriteZero, "failed to write whole buffer"));
        }
        Ok(())
    }

    #[cfg(not(all(r2cs, r2cs_cs_lists)))]
    fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
        while !buf.is_empty() {
            match self.write(buf) {
                Ok(0) => {
                    return Err(Error::new(ErrorKind::WriteZero, "failed to write whole buffer"));
                }
                Ok(n) => buf = &buf[n..],
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
        self.write_all(args.to_string().as_bytes())
    }

    fn by_ref(&mut self) -> &mut Self
    where
        Self: Sized,
    {
        self
    }
}
