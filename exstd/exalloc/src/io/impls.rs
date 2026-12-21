use crate::vec::Vec;
use std::io::{IoSlice, Result, Write};

impl Write for Vec<u8> {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        <Self as Write>::write_all(self, buf)?;
        Ok(buf.len())
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
        let mut len = 0;
        for buf in bufs {
            <Self as Write>::write_all(self, buf)?;
            len += buf.len();
        }
        Ok(len)
    }

    fn write_all(&mut self, buf: &[u8]) -> Result<()> {
        for &byte in buf {
            self.push(byte);
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
