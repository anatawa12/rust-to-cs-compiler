//! Integer methods with explicit overflow behavior, and `as` casts from floats.

#[cfg_attr(test, test)]
pub fn test_wrapping() {
    assert!(250u8.wrapping_add(10) == 4);
    assert!(0u8.wrapping_sub(1) == 255);
    assert!(127i8.wrapping_add(1) == -128);
    assert!((-128i8).wrapping_neg() == -128);
    assert!(0x1_0000_0001u64.wrapping_mul(0x1_0000_0001) == 0x2_0000_0001);
    assert!(u64::MAX.wrapping_mul(u64::MAX) == 1);
    assert!(i64::MIN.wrapping_sub(1) == i64::MAX);
    assert!(i32::MIN.wrapping_div(-1) == i32::MIN);
    assert!(i32::MIN.wrapping_rem(-1) == 0);
    assert!(0usize.wrapping_sub(1) == usize::MAX);
    assert!(0usize.saturating_sub(1) == 0);
    assert!(0usize.checked_sub(1) == None);
    assert!(usize::MIN == 0 && usize::MAX > 0);
    assert!(isize::MAX.wrapping_add(1) == isize::MIN);
}

#[cfg_attr(test, test)]
pub fn test_checked() {
    assert!(200u8.checked_add(55) == Some(255));
    assert!(200u8.checked_add(56).is_none());
    assert!(5u32.checked_sub(6).is_none());
    assert!(i16::MIN.checked_neg().is_none());
    assert!(10i32.checked_div(0).is_none());
    assert!(i32::MIN.checked_div(-1).is_none());
    assert!(i32::MIN.checked_rem(-1).is_none());
    assert!(7i32.checked_rem(3) == Some(1));
    assert!(u64::MAX.checked_mul(2).is_none());
    assert!((1u64 << 32).checked_mul(1 << 31) == Some(1 << 63));
    assert!(i64::MIN.checked_mul(-1).is_none());
    assert!((-3i64).checked_mul(4) == Some(-12));
    assert!(usize::MAX.checked_add(1).is_none());
    assert!(isize::MIN.checked_sub(1).is_none());
}

#[cfg_attr(test, test)]
pub fn test_saturating() {
    assert!(250u8.saturating_add(10) == 255);
    assert!(3usize.saturating_sub(5) == 0);
    assert!(1usize.saturating_sub(1) == 0);
    assert!(100i8.saturating_add(100) == 127);
    assert!((-100i8).saturating_sub(100) == -128);
    assert!((-100i8).saturating_mul(2) == -128);
    assert!((-100i8).saturating_mul(-2) == 127);
    assert!(u64::MAX.saturating_mul(3) == u64::MAX);
    assert!(i64::MAX.saturating_add(1) == i64::MAX);
    assert!(isize::MIN.saturating_sub(1) == isize::MIN);
}

#[cfg_attr(test, test)]
pub fn test_overflowing() {
    assert!(255u8.overflowing_add(1) == (0, true));
    assert!(1u8.overflowing_add(1) == (2, false));
    assert!(i32::MAX.overflowing_mul(2) == (-2, true));
    assert!(0u64.overflowing_sub(1) == (u64::MAX, true));
    assert!(i64::MIN.overflowing_add(-1) == (i64::MAX, true));
}

fn f64_to_i32(x: f64) -> i32 {
    x as i32
}

fn f64_to_u8(x: f64) -> u8 {
    x as u8
}

fn f32_to_u64(x: f32) -> u64 {
    x as u64
}

fn f64_to_i64(x: f64) -> i64 {
    x as i64
}

fn f64_to_usize(x: f64) -> usize {
    x as usize
}

#[cfg_attr(test, test)]
pub fn test_float_to_int() {
    assert!(f64_to_i32(1.9) == 1);
    assert!(f64_to_i32(-1.9) == -1);
    assert!(f64_to_i32(f64::NAN) == 0);
    assert!(f64_to_i32(1e10) == i32::MAX);
    assert!(f64_to_i32(-1e10) == i32::MIN);
    assert!(f64_to_i32(f64::INFINITY) == i32::MAX);
    assert!(f64_to_u8(300.0) == 255);
    assert!(f64_to_u8(-5.0) == 0);
    assert!(f64_to_u8(254.99) == 254);
    assert!(f32_to_u64(-1.0) == 0);
    assert!(f32_to_u64(f32::INFINITY) == u64::MAX);
    assert!(f32_to_u64(1e20) == u64::MAX);
    assert!(f32_to_u64(16777216.0) == 16777216);
    assert!(f64_to_i64(9.3e18) == i64::MAX);
    assert!(f64_to_i64(-9.3e18) == i64::MIN);
    assert!(f64_to_i64(-9.2e18) == -9_200_000_000_000_000_000);
    assert!(f64_to_usize(f64::NEG_INFINITY) == 0);
    assert!(f64_to_usize(42.5) == 42);
}

// a cast as the receiver of a method: `(v as f64).copysign(sign)` (serde_core's float visitors)
#[cfg_attr(test, test)]
pub fn test_cast_receiver() {
    let v: f32 = 1.5;
    assert!((v as f64).copysign(-1.0) == -1.5);
    assert!((-2.5f64).copysign(1.0) == 2.5);
}

// a prefix operator as the receiver of a method: `(-x).abs()`
#[cfg_attr(test, test)]
pub fn test_prefix_receiver() {
    let x = 1.5f64;
    assert!((-x).copysign(1.0) == 1.5);
    assert!((-x).is_sign_negative());
}
