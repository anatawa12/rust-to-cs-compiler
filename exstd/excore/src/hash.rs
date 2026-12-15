//! `Hash` and `Hasher` like `core::hash`.
//!
//! The transpiler does not emit impls for builtin types (integers, `str`, ...),
//! so `Hash` for them is hand-written in `dotnet/r2CsRuntime/Core/Hash.cs`.
//! Integers are written in little endian.

pub trait Hasher {
    fn finish(&self) -> u64;
    fn write(&mut self, bytes: &[u8]);

    fn write_u8(&mut self, i: u8) {
        self.write(&[i])
    }

    fn write_u16(&mut self, i: u16) {
        self.write(&[i as u8, (i >> 8) as u8])
    }

    fn write_u32(&mut self, i: u32) {
        self.write(&[i as u8, (i >> 8) as u8, (i >> 16) as u8, (i >> 24) as u8])
    }

    fn write_u64(&mut self, i: u64) {
        self.write(&[
            i as u8,
            (i >> 8) as u8,
            (i >> 16) as u8,
            (i >> 24) as u8,
            (i >> 32) as u8,
            (i >> 40) as u8,
            (i >> 48) as u8,
            (i >> 56) as u8,
        ])
    }

    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64)
    }

    fn write_i8(&mut self, i: i8) {
        self.write_u8(i as u8)
    }

    fn write_i16(&mut self, i: i16) {
        self.write_u16(i as u16)
    }

    fn write_i32(&mut self, i: i32) {
        self.write_u32(i as u32)
    }

    fn write_i64(&mut self, i: i64) {
        self.write_u64(i as u64)
    }

    fn write_isize(&mut self, i: isize) {
        self.write_usize(i as usize)
    }

    fn write_length_prefix(&mut self, len: usize) {
        self.write_usize(len);
    }

    fn write_str(&mut self, s: &str) {
        self.write(s.as_bytes());
        self.write_u8(0xff);
    }
}

pub trait Hash {
    fn hash<H: Hasher>(&self, state: &mut H);
}
