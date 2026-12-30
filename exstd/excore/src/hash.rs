//! `Hash` and `Hasher` like `core::hash`. Integers are written in little endian.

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

pub trait BuildHasher {
    type Hasher: Hasher;

    fn build_hasher(&self) -> Self::Hasher;

    fn hash_one<T: Hash>(&self, x: T) -> u64
    where
        Self: Sized,
        Self::Hasher: Hasher,
    {
        let mut hasher = self.build_hasher();
        x.hash(&mut hasher);
        hasher.finish()
    }
}

pub trait Hash {
    fn hash<H: Hasher>(&self, state: &mut H);

    fn hash_slice<H: Hasher>(data: &[Self], state: &mut H)
    where
        Self: Sized,
    {
        let mut i = 0;
        while i < data.len() {
            Hash::hash(&data[i], state);
            i += 1;
        }
    }
}

/// The impls for the builtin types, in the same module as core.
mod impls {
    use super::{Hash, Hasher};

    macro_rules! impl_write {
        ($($t:ty => $write:ident,)*) => {
            $(
                impl Hash for $t {
                    fn hash<H: Hasher>(&self, state: &mut H) {
                        state.$write(*self)
                    }
                }
            )*
        };
    }

    impl_write! {
        u16 => write_u16,
        u32 => write_u32,
        u64 => write_u64,
        usize => write_usize,
        i8 => write_i8,
        i16 => write_i16,
        i32 => write_i32,
        i64 => write_i64,
        isize => write_isize,
    }
    // TODO: i128 / u128

    impl Hash for u8 {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_u8(*self)
        }

        // core hashes `[u8]` with a single `write` (and all the integers so)
        fn hash_slice<H: Hasher>(data: &[u8], state: &mut H) {
            state.write(data)
        }
    }

    impl Hash for bool {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_u8(if *self { 1 } else { 0 })
        }
    }

    impl Hash for char {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_u32(char_code(*self))
        }
    }

    /// `c as u32`, which is not converted for C# `Rune`
    #[cfg_attr(r2cs, r2cs_native)]
    fn char_code(c: char) -> u32 {
        c as u32
    }

    impl Hash for str {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_i32(str_hash(self));
        }
    }

    #[cfg_attr(r2cs, r2cs_cs = "{_s}.GetHashCode()")]
    fn str_hash(_s: &str) -> i32 {
        unimplemented!()
    }

    impl Hash for () {
        fn hash<H: Hasher>(&self, _state: &mut H) {}
    }

    // the type parameters are named like those of `impl_hash_tuple!` of core
    macro_rules! impl_hash_tuple {
        ($( ($($T:ident $i:tt),+) )+) => {
            $(
                impl<$($T: Hash),+> Hash for ($($T,)+) {
                    fn hash<S: Hasher>(&self, state: &mut S) {
                        $( Hash::hash(&self.$i, state); )+
                    }

                    // the default method, written here because its type parameter `H` is that of
                    // the impl of 8 or more elements in C#, where they cannot have the same name
                    // TODO: rename the type parameters of a forwarded default method that are
                    //  those of the impl
                    fn hash_slice<S: Hasher>(data: &[Self], state: &mut S) {
                        let mut i = 0;
                        while i < data.len() {
                            Hash::hash(&data[i], state);
                            i += 1;
                        }
                    }
                }
            )+
        };
    }

    impl_hash_tuple! {
        (T 0)
        (T 0, B 1)
        (T 0, B 1, C 2)
        (T 0, B 1, C 2, D 3)
        (T 0, B 1, C 2, D 3, E 4)
        (T 0, B 1, C 2, D 3, E 4, F 5)
        (T 0, B 1, C 2, D 3, E 4, F 5, G 6)
        (T 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7)
        (T 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8)
        (T 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9)
        (T 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10)
        (T 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11)
    }

    impl<T: Hash> Hash for [T] {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len());
            Hash::hash_slice(self, state)
        }
    }

    impl<T: ?Sized + Hash> Hash for &T {
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(*self, state);
        }
    }

    impl<T: ?Sized + Hash> Hash for &mut T {
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&**self, state);
        }
    }
}
