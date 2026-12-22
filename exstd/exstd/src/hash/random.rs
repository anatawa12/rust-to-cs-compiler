use excore::hash::Hasher;

/// FNV-1a. Unlike std (SipHash-1-3), this is not resistant to HashDoS,
/// which is not a concern for VPAI.
pub struct DefaultHasher {
    state: u64,
}

impl DefaultHasher {
    pub fn new() -> DefaultHasher {
        DefaultHasher {
            state: 0xcbf2_9ce4_8422_2325,
        }
    }
}

impl Default for DefaultHasher {
    fn default() -> DefaultHasher {
        DefaultHasher::new()
    }
}

impl Hasher for DefaultHasher {
    fn finish(&self) -> u64 {
        self.state
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// The hasher builder of `HashMap`. The maps of the C# runtime hash with FNV-1a and have no
/// random keys, so this has no state.
#[derive(Clone, Debug)]
pub struct RandomState {}

impl RandomState {
    pub fn new() -> RandomState {
        RandomState {}
    }
}

impl Default for RandomState {
    fn default() -> RandomState {
        RandomState::new()
    }
}

impl excore::hash::BuildHasher for RandomState {
    type Hasher = DefaultHasher;

    fn build_hasher(&self) -> DefaultHasher {
        DefaultHasher::new()
    }
}
