use crate::Uuid;

/// The lowercase hyphenated form (`fmt::LowerHex` of the uuid crate)
impl core::fmt::Display for Uuid {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&format_hyphenated(self.as_bytes()))
    }
}

impl core::fmt::Debug for Uuid {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&format_hyphenated(self.as_bytes()))
    }
}

impl core::convert::From<Uuid> for String {
    fn from(uuid: Uuid) -> Self {
        format_hyphenated(uuid.as_bytes())
    }
}

fn format_hyphenated(src: &[u8; 16]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut dst = String::new();
    let mut i = 0;
    while i < 16 {
        if i == 4 || i == 6 || i == 8 || i == 10 {
            dst.push('-');
        }
        dst.push(HEX[(src[i] >> 4) as usize] as char);
        dst.push(HEX[(src[i] & 0x0f) as usize] as char);
        i += 1;
    }
    dst
}
