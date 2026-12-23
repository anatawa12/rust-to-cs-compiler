use crate::Uuid;

impl Uuid {
    /// Creates a random UUID.
    pub fn new_v4() -> Uuid {
        let mut bytes = random_bytes();
        // the version (4) and the variant (RFC 4122)
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Uuid::from_bytes(bytes)
    }
}

#[cfg_attr(r2cs, r2cs_cs = "System.Guid.NewGuid().ToByteArray()")]
fn random_bytes() -> [u8; 16] {
    unimplemented!()
}
