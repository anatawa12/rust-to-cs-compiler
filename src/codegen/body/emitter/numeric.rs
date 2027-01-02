//! Integer operators whose C# meaning differs from Rust.
//!
//! - C# promotes `sbyte` / `byte` / `short` / `ushort` operands to `int`, so the result of an
//!   arithmetic or bitwise operator on them is cast back to the Rust type. Overflow wraps, as in
//!   Rust release builds (C# is unchecked by default). Compound assignments (`+=` etc.) already
//!   convert back in C#.
//! - The C# shift amount must be `int`.
//! - The bitwise not of integers is `~` in C# (`!` is for `bool` only).
//! - `float as integer` saturates and maps NaN to 0, while a C# cast is undefined out of range.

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

    /// `code` of `expr as ty`.
    pub(super) fn emit_cast(&self, expr: &eir::Expr, ty: &Type<'db>, code: Code) -> Code {
        let from = self.eir_sem.type_of_expr(expr).original;
        let is_float = from.as_builtin().is_some_and(|b| b.is_float());
        if is_float && let Some(to) = ty.as_builtin().filter(|_| ty.is_int_or_uint()) {
            let name = to.name();
            let name = name.as_str();
            let mut method = String::from("FloatCast.To");
            method.push_str(&name[..1].to_uppercase());
            method.push_str(&name[1..]);
            return code!(method, "(", code, ")");
        }
        // `char` is `Rune`, whose code point is `Value`
        if from.as_builtin().is_some_and(|b| b.is_char()) && ty.is_int_or_uint() {
            return code!("((", self.rust_type_to_cs(ty), ") (", code, ").Value)");
        }
        // C# does not cast `bool` to integers (`false as usize + 1` counts the fields in
        // serde_derive's expansions)
        if from.as_builtin().is_some_and(|b| b.is_bool()) && ty.is_int_or_uint() {
            return code!("((", self.rust_type_to_cs(ty), ") ((", code, ") ? 1 : 0))");
        }
        // a field-less enum is a class: its discriminant is by the variant
        if let Some(hir::Adt::Enum(e)) = from.as_adt()
            && ty.is_int_or_uint()
        {
            let ty_cs = self.rust_type_to_cs(ty);
            let mut out = code!("((", code, ") switch { ");
            for variant in e.variants(self.db) {
                if crate::codegen::item_exclusion::is_skipped_variant(variant, self.db) {
                    continue;
                }
                let discriminant = variant.eval(self.db).unwrap_or_else(|e| {
                    panic!("the discriminant of {}: {e:?}", variant.name(self.db).as_str())
                });
                out = code!(
                    out,
                    self.cg.enum_variant_cs2(variant, vec![]),
                    " => (",
                    ty_cs.clone(),
                    ") ",
                    discriminant.to_string(),
                    ", "
                );
            }
            return code!(out, "})");
        }
        if ty.as_builtin().is_some_and(|b| b.is_char()) && from.is_int_or_uint() {
            // only `u8` can be cast to `char`
            return code!("new Rune { Value = ", code, " }");
        }
        // parenthesized: a C# cast binds looser than a member access (`(v as f64).copysign(s)`)
        code!("((", self.rust_type_to_cs(ty), ") ", code, ")")
    }
}
