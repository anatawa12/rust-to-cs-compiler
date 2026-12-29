//! Code that the transpiler reports instead of converting it silently into something else.

pub fn c_string() -> usize {
    let s = c"abc"; //~ ERROR r2cs_unsupported_c_string
    s.count_bytes()
}

pub fn inner_module() -> i32 {
    mod inner { //~ ERROR r2cs_unsupported_inner_item
        pub fn value() -> i32 {
            1
        }
    }
    inner::value()
}

pub fn tuple_parameter((a, b): (i32, i32)) -> i32 { //~ ERROR r2cs_unsupported_parameter_pattern
    a + b
}

pub fn loop_value(n: i32) -> i32 {
    1 + loop { //~ ERROR r2cs_unsupported_loop_expr
        break n;
    }
}

pub fn continue_in_expression(values: &[Option<i32>]) -> i32 {
    let mut sum = 0;
    for value in values {
        sum += match value {
            Some(v) => *v,
            None => continue, //~ ERROR r2cs_unsupported_continue_expr
        };
    }
    sum
}

// cfgs on the OS are of the machine that transpiles, but the C# output runs on every OS
pub fn line_end() -> &'static str {
    cfg_select! { //~ ERROR r2cs_unsupported_os_cfg
        windows => "\r\n",
        _ => "\n",
    }
}

#[cfg(windows)] //~ ERROR r2cs_unsupported_os_cfg
pub fn windows_only() {}

pub struct Flags {
    #[cfg(unix)] //~ ERROR r2cs_unsupported_os_cfg
    pub mode: u32,
}

pub fn statement() -> u32 {
    let mut flags = 0;
    #[cfg(target_os = "macos")] //~ ERROR r2cs_unsupported_os_cfg
    {
        flags = 1;
    }
    flags
}

cfg_select! { //~ ERROR r2cs_unsupported_os_cfg
    unix => {
        pub const SEPARATOR: char = '/';
    }
    _ => {
        pub const SEPARATOR: char = '\\';
    }
}

// not reported: not transpiled
#[cfg(not(r2cs))]
pub fn native_only() {
    #[cfg(windows)]
    fn inner() {}
}

#[cfg_attr(r2cs, r2cs_native)]
pub fn hand_written() -> &'static str {
    cfg_select! {
        windows => "\r\n",
        _ => "\n",
    }
}

// not reported: false when transpiling, on every OS
#[cfg(all(windows, not(r2cs)))]
pub const WINDOWS_ONLY: u32 = 1;

// not reported: the C# output runs on Windows, Linux and macOS, which are all one of these
#[cfg(any(unix, windows))]
pub const ON_EVERY_OS: u32 = 1;

#[cfg(target_os = "linux")] //~ ERROR r2cs_unsupported_os_cfg
pub const LINUX_ONLY: u32 = 1;

pub struct Point {
    pub x: i32,
}

// assigning through `&mut` replaces the contents of the C# object: only enums, `String` and `Vec`
pub fn assign_through_reference(point: &mut Point, s: &mut String) {
    *point = Point { x: 1 }; //~ ERROR r2cs_unsupported_assignment_through_reference
    *s = String::new();
}

// `r2cs_unwrapped`: only `?` takes its result, and it returns only `Ok(..)`, `Err(..)` and the calls

#[cfg_attr(r2cs, r2cs_unwrapped)]
pub fn unwrapped(x: u32) -> Result<u32, String> {
    Ok(x)
}

#[cfg_attr(r2cs, r2cs_unwrapped)]
pub fn unwrapped_returns_result(x: Result<u32, String>) -> Result<u32, String> {
    x //~ ERROR r2cs_unsupported_unwrapped_result
}

pub fn unwrapped_as_result() -> bool {
    unwrapped(1).is_ok() //~ ERROR r2cs_unsupported_unwrapped_result
}
