use std::ops::Deref;

pub struct IoSlice<'a>(&'a [u8]);

impl<'a> IoSlice<'a> {
    pub fn new(buf: &'a [u8]) -> IoSlice<'a> {
        IoSlice(buf)
    }
}

impl<'a> Deref for IoSlice<'a> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.0
    }
}
