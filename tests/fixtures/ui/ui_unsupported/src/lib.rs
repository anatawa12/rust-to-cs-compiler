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

// assigning through `&mut` replaces the contents of the C# object: only enums and `Vec`
pub fn assign_through_reference(point: &mut Point, v: &mut Vec<u32>) {
    *point = Point { x: 1 }; //~ ERROR r2cs_unsupported_assignment_through_reference
    *v = Vec::new();
}

// `r2cs_exception`: the variants cannot be looked at, except in `Display`

#[cfg_attr(r2cs, r2cs_exception = "r2CsRuntime.RustException")]
pub enum ExceptionEnum {
    A,
    B,
}

impl std::fmt::Display for ExceptionEnum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::A => f.write_str("a"),
            Self::B => f.write_str("b"),
        }
    }
}

pub fn exception_pattern(e: &ExceptionEnum) -> bool {
    matches!(e, ExceptionEnum::A) //~ ERROR r2cs_unsupported_exception_enum
}

#[cfg_attr(r2cs, r2cs_exception = "r2CsRuntime.RustException")]
pub enum ExceptionNotMatched {
    A, //~ ERROR r2cs_unsupported_exception_enum
}

impl std::fmt::Display for ExceptionNotMatched {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a")
    }
}

// the offsets and the length of strings are those of UTF-8 in Rust, and of UTF-16 in C#

pub fn str_offsets(s: &str, mut string: String, name: &std::ffi::OsStr) -> usize {
    let at = s.find('a').unwrap_or(s.len()); //~ ERROR r2cs_unsupported_str_offset r2cs_unsupported_str_offset
    let _ = &s[at..]; //~ ERROR r2cs_unsupported_str_offset
    let _ = &string[1..]; //~ ERROR r2cs_unsupported_str_offset
    let _ = s.get(at..); //~ ERROR r2cs_unsupported_str_offset
    let _ = Some(s).map(str::len); //~ ERROR r2cs_unsupported_str_offset
    string.truncate(1); //~ ERROR r2cs_unsupported_str_offset
    let boxed: Box<str> = string.into();
    boxed.len() + name.len() //~ ERROR r2cs_unsupported_str_offset r2cs_unsupported_str_offset
}

// not on the offsets of a string: not reported
pub fn str_without_offsets(s: &str) -> usize {
    let bytes = &s.as_bytes()[..];
    let _ = (&s[..], s.split_once('a'), s.strip_prefix("a"));
    bytes.len()
}

// a part of a slice, an array or a `Vec` cannot be taken with `--cs-lists`
pub fn subslices(v: &Vec<u8>, a: [u8; 4], s: &[u8]) {
    let _ = &v[1..]; //~ ERROR r2cs_unsupported_subslice
    let _ = &a[..2]; //~ ERROR r2cs_unsupported_subslice
    let _ = &s[1..=2]; //~ ERROR r2cs_unsupported_subslice
    let _ = s.split_first(); //~ ERROR r2cs_unsupported_subslice
    let _ = s.strip_prefix(b"a"); //~ ERROR r2cs_unsupported_subslice
    let _ = v.windows(2); //~ ERROR r2cs_unsupported_subslice
    let _ = (&v[..], s.starts_with(b"a"), v.first(), s.get(1));
}
