//! panic!, unreachable! and assert!.
//!
//! `pub fn panic_*()` must panic. Rust checks the message with `should_panic(expected)`, and
//! dotnet/r2CsFixture.Tests/PanicTest.cs checks the message of the C# PanicException.

fn pick(value: u32) -> u32 {
    match value {
        0 => 10,
        1 => unreachable!("value is {}", value),
        _ => panic!("too large: {value}"),
    }
}

#[cfg_attr(test, test)]
pub fn test_no_panic() {
    assert!(pick(0) == 10);
    assert!(pick(0) == 10, "pick(0) is {}", pick(0));
    let positive = if pick(0) > 0 { true } else { unreachable!() };
    assert!(positive);
}

#[cfg_attr(test, test, should_panic(expected = "explicit panic"))]
pub fn panic_without_message() {
    panic!();
}

#[cfg_attr(test, test, should_panic(expected = "too large: 5"))]
pub fn panic_with_format() {
    pick(5);
}

// `panic!("{}", x)` expands to `panic_display(&x)`, without the format string
#[cfg_attr(test, test, should_panic(expected = "value: 7"))]
pub fn panic_display() {
    let message = "value: 7";
    panic!("{}", message);
}

#[cfg_attr(test, test, should_panic(expected = "internal error: entered unreachable code"))]
pub fn panic_unreachable() {
    let value = 2;
    if value == 2 {
        unreachable!();
    }
}

#[cfg_attr(
    test,
    test,
    should_panic(expected = "internal error: entered unreachable code: value is 1")
)]
pub fn panic_unreachable_with_format() {
    pick(1);
}

#[cfg_attr(test, test, should_panic(expected = "assertion failed: pick(0) == 11"))]
pub fn panic_assert() {
    assert!(pick(0) == 11);
}

#[cfg_attr(test, test, should_panic(expected = "pick(0) is 10, not {11}"))]
pub fn panic_assert_with_format() {
    assert!(pick(0) == 11, "pick(0) is {}, not {{11}}", pick(0));
}
