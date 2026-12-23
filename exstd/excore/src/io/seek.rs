/// `std::io::SeekFrom` (in `core::io::seek` of the real std).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum SeekFrom {
    Start(u64),
    End(i64),
    Current(i64),
}
