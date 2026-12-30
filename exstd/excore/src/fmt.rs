pub trait Write {
    fn write_str(&mut self, s: &str) -> Result;

    // hand-written (`Core/Fmt.cs`)
    #[cfg_attr(r2cs, r2cs_native)]
    fn write_char(&mut self, c: char) -> Result {
        self.write_str(c.encode_utf8(&mut [0; 4]))
    }

    // hand-written (`Core/Fmt.cs`): `Arguments` is the formatted string in C#
    #[cfg_attr(r2cs, r2cs_native)]
    fn write_fmt(&mut self, args: std::fmt::Arguments<'_>) -> Result {
        self.write_str(args.as_str().unwrap_or_default())
    }
}

impl<W: Write + ?Sized> Write for &mut W {
    fn write_str(&mut self, s: &str) -> Result {
        (**self).write_str(s)
    }

    fn write_char(&mut self, c: char) -> Result {
        (**self).write_char(c)
    }

    fn write_fmt(&mut self, args: std::fmt::Arguments<'_>) -> Result {
        (**self).write_fmt(args)
    }
}

impl Write for Formatter<'_> {
    fn write_str(&mut self, s: &str) -> Result {
        Formatter::write_str(self, s)
    }
}

pub trait Debug {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result;
}

pub trait Display {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result;
}

#[derive(Copy, Clone)]
pub struct Error;

pub type Result = std::result::Result<(), Error>;

/// Always writes to a string in C#.
#[cfg_attr(r2cs, r2cs_cs_type = "System.Text.StringBuilder")]
pub struct Formatter<'a>(std::marker::PhantomData<&'a ()>);

impl<'a> Formatter<'a> {
    #[cfg_attr(r2cs, r2cs_cs = "{self}.Append({_s})")]
    pub fn write_str(&mut self, _s: &str) -> Result {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.Append({_args})")]
    pub fn write_fmt(&mut self, _args: std::fmt::Arguments<'_>) -> Result {
        unimplemented!()
    }

    // TODO: the flags of the format spec (`{:#}`): always the default
    pub fn alternate(&self) -> bool {
        false
    }

    pub fn debug_struct<'b>(&'b mut self, name: &str) -> DebugStruct<'a, 'b> {
        DebugStruct {
            result: self.write_str(name),
            fmt: self,
            has_fields: false,
        }
    }

    pub fn debug_tuple<'b>(&'b mut self, name: &str) -> DebugTuple<'a, 'b> {
        DebugTuple {
            result: self.write_str(name),
            fmt: self,
            has_fields: false,
        }
    }

    pub fn debug_list<'b>(&'b mut self) -> DebugList<'a, 'b> {
        DebugList {
            result: self.write_str("["),
            fmt: self,
            has_fields: false,
        }
    }
}

pub struct DebugStruct<'a, 'b> {
    fmt: &'b mut Formatter<'a>,
    result: Result,
    has_fields: bool,
}

impl<'a, 'b> DebugStruct<'a, 'b> {
    pub fn field(&mut self, name: &str, value: &dyn Debug) -> &mut Self {
        self.result = self.result.and_then(|_| {
            let prefix = if self.has_fields { ", " } else { " { " };
            self.fmt.write_str(prefix)?;
            self.fmt.write_str(name)?;
            self.fmt.write_str(": ")?;
            value.fmt(self.fmt)
        });

        self.has_fields = true;
        self
    }

    pub fn finish(&mut self) -> Result {
        if self.has_fields {
            self.result = self.result.and_then(|_| self.fmt.write_str(" }"));
        }
        self.result
    }
}

pub struct DebugTuple<'a, 'b> {
    fmt: &'b mut Formatter<'a>,
    result: Result,
    has_fields: bool,
}

impl<'a, 'b> DebugTuple<'a, 'b> {
    pub fn field(&mut self, value: &dyn Debug) -> &mut Self {
        self.result = self.result.and_then(|_| {
            let prefix = if self.has_fields { ", " } else { "(" };
            self.fmt.write_str(prefix)?;
            value.fmt(self.fmt)
        });

        self.has_fields = true;
        self
    }

    pub fn finish(&mut self) -> Result {
        if self.has_fields {
            self.result = self.result.and_then(|_| self.fmt.write_str(")"));
        }
        self.result
    }
}

pub struct DebugList<'a, 'b> {
    fmt: &'b mut Formatter<'a>,
    result: Result,
    has_fields: bool,
}

impl<'a, 'b> DebugList<'a, 'b> {
    pub fn entry(&mut self, entry: &dyn Debug) -> &mut Self {
        self.result = self.result.and_then(|_| {
            if self.has_fields {
                self.fmt.write_str(", ")?;
            }
            entry.fmt(self.fmt)
        });

        self.has_fields = true;
        self
    }

    pub fn entries<D, I>(&mut self, entries: I) -> &mut Self
    where
        D: Debug,
        I: IntoIterator<Item = D>,
    {
        for entry in entries {
            self.entry(&entry);
        }
        self
    }

    pub fn finish(&mut self) -> Result {
        self.result = self.result.and_then(|_| self.fmt.write_str("]"));
        self.result
    }
}

// The impls of the real core, in the same modules (`--dump-impls core::fmt::Display`). The
// numbers are written by the hand-written runtime (`Core/Fmt.cs`).

impl<T: ?Sized + Debug> Debug for &T {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        Debug::fmt(&**self, f)
    }
}

impl<T: ?Sized + Debug> Debug for &mut T {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        Debug::fmt(&**self, f)
    }
}

impl<T: ?Sized + Display> Display for &T {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        Display::fmt(&**self, f)
    }
}

impl<T: ?Sized + Display> Display for &mut T {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        Display::fmt(&**self, f)
    }
}

impl Debug for bool {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        Display::fmt(self, f)
    }
}

impl Display for bool {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(if *self { "true" } else { "false" })
    }
}

impl Debug for str {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        debug_str(self, f)
    }
}

impl Display for str {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(self)
    }
}

impl Debug for char {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        debug_char(*self, f)
    }
}

impl Display for char {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        display_char(*self, f)
    }
}

impl Debug for () {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("()")
    }
}

impl<T: Debug> Debug for [T] {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("[")?;
        let mut first = true;
        for item in self {
            if !first {
                f.write_str(", ")?;
            }
            first = false;
            Debug::fmt(item, f)?;
        }
        f.write_str("]")
    }
}

impl Debug for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("Error")
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("an error occurred when formatting an argument")
    }
}

/// `"text"`, escaped like `str::escape_debug`.
#[cfg_attr(r2cs, r2cs_native)]
fn debug_str(_value: &str, _f: &mut Formatter<'_>) -> Result {
    Ok(())
}

/// `'c'`, escaped like `char::escape_debug`.
#[cfg_attr(r2cs, r2cs_native)]
fn debug_char(_value: char, _f: &mut Formatter<'_>) -> Result {
    Ok(())
}

#[cfg_attr(r2cs, r2cs_native)]
fn display_char(_value: char, _f: &mut Formatter<'_>) -> Result {
    Ok(())
}

pub mod num {
    use super::{Debug, Display, Formatter, Result};

    macro_rules! debug_impls {
        ($($t:ident)*) => {
            $(
                impl Debug for $t {
                    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                        Display::fmt(self, f)
                    }
                }
            )*
        };
    }

    debug_impls! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize i128 u128 }

    // in `core::fmt::num` (not `imp`) as in core
    impl Display for i128 {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            display_i128(*self, f)
        }
    }

    impl Display for u128 {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            display_u128(*self, f)
        }
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn display_i128(_value: i128, _f: &mut Formatter<'_>) -> Result {
        Ok(())
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn display_u128(_value: u128, _f: &mut Formatter<'_>) -> Result {
        Ok(())
    }

    pub mod imp {
        use super::super::{Display, Formatter, Result};

        macro_rules! display_impls {
            ($via:ident $wide:ident: $($t:ident)*) => {
                $(
                    impl Display for $t {
                        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                            $via(*self as $wide, f)
                        }
                    }
                )*
            };
        }

        display_impls! { display_signed i64: i8 i16 i32 i64 isize }
        display_impls! { display_unsigned u64: u8 u16 u32 u64 usize }

        #[cfg_attr(r2cs, r2cs_native)]
        fn display_signed(_value: i64, _f: &mut Formatter<'_>) -> Result {
            Ok(())
        }

        #[cfg_attr(r2cs, r2cs_native)]
        fn display_unsigned(_value: u64, _f: &mut Formatter<'_>) -> Result {
            Ok(())
        }
    }
}

pub mod float {
    use super::{Debug, Display, Formatter, Result};

    impl Debug for f32 {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            debug_f32(*self, f)
        }
    }

    impl Display for f32 {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            display_f32(*self, f)
        }
    }

    impl Debug for f64 {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            debug_f64(*self, f)
        }
    }

    impl Display for f64 {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            display_f64(*self, f)
        }
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn debug_f32(_value: f32, _f: &mut Formatter<'_>) -> Result {
        Ok(())
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn display_f32(_value: f32, _f: &mut Formatter<'_>) -> Result {
        Ok(())
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn debug_f64(_value: f64, _f: &mut Formatter<'_>) -> Result {
        Ok(())
    }

    #[cfg_attr(r2cs, r2cs_native)]
    fn display_f64(_value: f64, _f: &mut Formatter<'_>) -> Result {
        Ok(())
    }
}

// the type parameters are named like those of the real core (`(U, T)` for a pair), so the
// witnesses get the same names
macro_rules! tuple_debug_impls {
    ($( ($close:literal; $($T:ident $i:tt),+) )+) => {
        $(
            impl<$($T: Debug),+> Debug for ($($T,)+) {
                #[allow(unused_assignments)]
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    f.write_str("(")?;
                    let mut first = true;
                    $(
                        if !first {
                            f.write_str(", ")?;
                        }
                        first = false;
                        Debug::fmt(&self.$i, f)?;
                    )+
                    f.write_str($close)
                }
            }
        )+
    };
}

tuple_debug_impls! {
    // `(a,)` for a 1-tuple
    (",)"; T 0)
    (")"; U 0, T 1)
    (")"; V 0, U 1, T 2)
    (")"; W 0, V 1, U 2, T 3)
}
