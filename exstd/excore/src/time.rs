use crate::fmt::{Debug, Display, Formatter, Result};

const NANOS_PER_SEC: u32 = 1_000_000_000;
const NANOS_PER_MILLI: u32 = 1_000_000;
const NANOS_PER_MICRO: u32 = 1_000;

/// `core::time::Duration` (re-exported as `std::time::Duration`)
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Duration {
    secs: u64,
    nanos: u32,
}

impl Duration {
    pub const ZERO: Duration = Duration { secs: 0, nanos: 0 };

    pub fn new(secs: u64, nanos: u32) -> Duration {
        let extra = (nanos / NANOS_PER_SEC) as u64;
        let secs = match secs.checked_add(extra) {
            Some(secs) => secs,
            None => panic!("overflow in Duration::new"),
        };
        Duration { secs, nanos: nanos % NANOS_PER_SEC }
    }

    pub fn from_secs(secs: u64) -> Duration {
        Duration { secs, nanos: 0 }
    }

    pub fn from_millis(millis: u64) -> Duration {
        Duration {
            secs: millis / 1_000,
            nanos: (millis % 1_000) as u32 * NANOS_PER_MILLI,
        }
    }

    pub fn as_secs(&self) -> u64 {
        self.secs
    }

    pub fn subsec_nanos(&self) -> u32 {
        self.nanos
    }

    pub fn subsec_millis(&self) -> u32 {
        self.nanos / NANOS_PER_MILLI
    }
}

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// `integer.fraction` followed by `suffix`, with the digits of the fraction (`fractional_part`
/// over `divisor * 10`) up to the last one that is not zero: the real one without a precision
fn fmt_decimal(
    f: &mut Formatter<'_>,
    integer_part: u64,
    mut fractional_part: u32,
    mut divisor: u32,
    suffix: &str,
) -> Result {
    Display::fmt(&integer_part, f)?;
    if fractional_part > 0 {
        f.write_str(".")?;
        while fractional_part > 0 && divisor > 0 {
            f.write_str(DIGITS[(fractional_part / divisor) as usize])?;
            fractional_part %= divisor;
            divisor /= 10;
        }
    }
    f.write_str(suffix)
}

impl Debug for Duration {
    // `1.5s`, `12.345ms`, `250µs`, `100ns`
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        if self.secs > 0 {
            fmt_decimal(f, self.secs, self.nanos, NANOS_PER_SEC / 10, "s")
        } else if self.nanos >= NANOS_PER_MILLI {
            fmt_decimal(
                f,
                (self.nanos / NANOS_PER_MILLI) as u64,
                self.nanos % NANOS_PER_MILLI,
                NANOS_PER_MILLI / 10,
                "ms",
            )
        } else if self.nanos >= NANOS_PER_MICRO {
            fmt_decimal(
                f,
                (self.nanos / NANOS_PER_MICRO) as u64,
                self.nanos % NANOS_PER_MICRO,
                NANOS_PER_MICRO / 10,
                "µs",
            )
        } else {
            fmt_decimal(f, self.nanos as u64, 0, 1, "ns")
        }
    }
}
