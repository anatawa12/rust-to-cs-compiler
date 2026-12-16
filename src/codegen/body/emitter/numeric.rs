//! Integer operators whose C# meaning differs from Rust.
//!
//! - C# promotes `sbyte` / `byte` / `short` / `ushort` operands to `int`, so the result of an
//!   arithmetic or bitwise operator on them is cast back to the Rust type. Overflow wraps, as in
//!   Rust release builds (C# is unchecked by default). Compound assignments (`+=` etc.) already
//!   convert back in C#.
//! - The C# shift amount must be `int`.
//! - The bitwise not of integers is `~` in C# (`!` is for `bool` only).

use super::*;

impl<'g, 'db> EirEmitter<'g, 'db> {
    /// The C# type of `ty` if it is an integer type that C# promotes to `int` in operators.
    fn narrow_integer_cs(ty: &Type<'db>) -> Option<&'static str> {
        let builtin = ty.as_builtin()?;
        Some(match builtin.name().as_str() {
            "i8" => "sbyte",
            "u8" => "byte",
            "i16" => "short",
            "u16" => "ushort",
            _ => return None,
        })
    }

    /// `code` of an operator expression `expr`, cast back to its Rust type if C# promotes it.
    pub(super) fn cast_back_promoted(&self, expr: &eir::Expr, code: Code) -> Code {
        let ty = self.eir_sem.type_of_expr(expr);
        match Self::narrow_integer_cs(&ty.original) {
            Some(cs) => code!("((", cs, ")", code, ")"),
            None => code,
        }
    }

    /// The shift amount `rhs` as a C# `int`.
    pub(super) fn shift_amount(&self, rhs: &eir::Expr, code: Code) -> Code {
        let ty = self.eir_sem.type_of_expr(rhs).original.strip_references();
        if ty.as_builtin().is_some_and(|b| b.name().as_str() == "i32") {
            code
        } else {
            code!("(int)", code)
        }
    }

    /// Whether the `!` of `expr` is the bitwise not of an integer (`~` in C#).
    pub(super) fn is_bitwise_not(&self, expr: &eir::Expr) -> bool {
        self.eir_sem.type_of_expr(expr).original.is_int_or_uint()
    }
}
