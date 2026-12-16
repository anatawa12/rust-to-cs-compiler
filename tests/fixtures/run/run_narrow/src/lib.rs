//! Integer operators: C# promotes i8 / u8 / i16 / u16 operands to int, has no `!` for integers,
//! and takes only int shift amounts. Overflow wraps (overflow-checks are off in Cargo.toml).

// rustc rejects the overflows of known values otherwise
#![allow(arithmetic_overflow)]

fn add_u8(a: u8, b: u8) -> u8 {
    a + b
}

fn mul_then_compare(a: u8, b: u8) -> bool {
    let c = a * b;
    c > 100
}

#[cfg_attr(test, test)]
pub fn test_wrapping_arithmetic() {
    assert!(add_u8(200, 100) == 44);
    // 200 * 2 = 400 wraps to 144
    assert!(mul_then_compare(200, 2));
    // 20 * 13 = 260 wraps to 4
    assert!(!mul_then_compare(20, 13));
    let a: u16 = 65535;
    let b: u16 = 2;
    assert!((a + b) as u32 == 1);
    let c: i16 = -32768;
    assert!(c - 1 == 32767);
    let d: i8 = -128;
    assert!(-d == -128);
    let e: u8 = 0;
    assert!(e - 1 == 255);
}

#[cfg_attr(test, test)]
pub fn test_bitwise() {
    let a: u8 = 0b1010_0000;
    assert!(!a == 0b0101_1111);
    let b: i32 = 5;
    assert!(!b == -6);
    assert!(a & 0x0f | 1 == 1);
    assert!(a ^ 0xff == 0b0101_1111);
    let flag = false;
    assert!(!flag);
}

#[cfg_attr(test, test)]
pub fn test_shift() {
    let a: u8 = 0b0110_0000;
    assert!(a << 2 == 0b1000_0000);
    assert!(a >> 5 == 3);
    let b: u64 = 1;
    let amount: u32 = 40;
    assert!(b << amount == 1 << 40);
    let amount8: u8 = 3;
    let mut c: u16 = 1;
    c <<= amount8;
    assert!(c == 8);
    let mut d: u8 = 200;
    d += 100;
    assert!(d == 44);
}

#[cfg_attr(test, test)]
pub fn test_closure() {
    let values: Vec<u8> = vec![1, 2, 255];
    let next: Vec<u8> = values.iter().map(|x| x + 1).collect();
    assert!(next == vec![2, 3, 0]);
    let sum: u8 = values.iter().map(|x| x / 2).sum();
    assert!(sum == 0 + 1 + 127);
}
