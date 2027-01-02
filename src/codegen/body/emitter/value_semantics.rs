//! Errors for Rust code whose meaning C# cannot keep, because a C# value differs in how it is
//! shared from the Rust value.
//!
//! - A `&mut` to a value of a C# value type (primitives, unit, tuples, and `String`, `PathBuf` etc.,
//!   which are the immutable `string`; the methods that change them are assignments, see `strings`) is a copy of the value
//!   in C# (`&mut x` is emitted as `x`), so a write through it does not reach the place.
//!   `mem::replace` / `take` / `swap` are fine: their places are passed by C# `ref`.
//! - A `Copy` struct or enum is a C# class, so a copy of it shares the object with the original,
//!   and a write into one changes the other.
//! - The same for an `r2cs_immutable` type, whose `Clone` shares the object: its fields are not
//!   written, borrowed `&mut` or replaced, and its values are not replaced through a reference.
//!
//! Each case is reported by `diagnostics::error` with the `r2cs_unsupported_*` name that is also
//! written into the output, which makes the C# build fail at the place.

use crate::codegen::item_exclusion;
use super::*;

/// What a write or a borrow would break.
enum Violation {
    /// taking a `&mut` to a C# value type
    MutRefToValueType,
    /// a write through a `&mut` to a C# value type
    WriteThroughValueTypeRef,
    /// a write into a `Copy` value represented by a C# class
    SharedCopyMutation,
    /// a write into a value of an `r2cs_immutable` type
    ImmutableMutation,
}

impl Violation {
    fn marker(&self) -> &'static str {
        match self {
            Violation::MutRefToValueType => "r2cs_unsupported_mut_ref_to_value_type",
            Violation::WriteThroughValueTypeRef => "r2cs_unsupported_write_through_value_type_ref",
            Violation::SharedCopyMutation => "r2cs_unsupported_write_into_shared_copy",
            Violation::ImmutableMutation => "r2cs_unsupported_write_into_immutable",
        }
    }

    fn describe(&self) -> &'static str {
        match self {
            Violation::MutRefToValueType => {
                "a `&mut` to a C# value type is a copy of the value, so writes through it are lost"
            }
            Violation::WriteThroughValueTypeRef => {
                "a write through `&mut` to a C# value type does not reach the place"
            }
            Violation::SharedCopyMutation => {
                "a write into a Copy struct / enum changes its copies, which share the C# object"
            }
            Violation::ImmutableMutation => {
                "a write into an `r2cs_immutable` value changes its clones, which share the C# object"
            }
        }
    }
}

impl<'g, 'db> EirEmitter<'g, 'db> {
    /// Primitives (but `str`), unit, tuples, and `String`, `PathBuf` etc. (the C# `string`, which is immutable).
    /// A variable of them is changed only by an assignment to it, so a Rust `&mut` to them cannot
    /// be represented by the value.
    pub(super) fn is_cs_value_type(&self, ty: &Type<'db>) -> bool {
        self.is_string(ty) || ty.as_builtin().is_some_and(|b| !b.is_str()) || ty.is_unit()
            || ty.is_tuple()
            || ty.as_adt().is_some_and(|adt| item_exclusion::is_cs_enum(adt, self.db))
    }

    /// A `Copy` struct or enum: a C# class, shared by its copies.
    fn is_shared_copy_type(&self, ty: &Type<'db>) -> bool {
        ty.as_adt().is_some()
            && !self.is_cs_value_type(ty)
            && (self.cg.lang_items.Copy()).is_some_and(|copy| ty.impls_trait(self.db, copy, &[]))
    }

    fn is_immutable_type(&self, ty: &Type<'db>) -> bool {
        ty.as_adt().is_some_and(|adt| item_exclusion::is_immutable(adt, self.db))
    }

    /// The pointee of a `&mut` type.
    fn mut_ref_pointee(ty: &Type<'db>) -> Option<Type<'db>> {
        match ty.as_reference() {
            Some((inner, hir::Mutability::Mut)) => Some(inner),
            _ => None,
        }
    }

    /// An expression that denotes a place a `&mut` can be taken to (a variable, a field, an
    /// element), not a temporary.
    fn is_place_expr(&self, expr: &eir::Expr) -> bool {
        match expr {
            eir::Expr::PathExpr(path) => self.eir_sem.resolve_path_binding(path.path()).is_some(),
            eir::Expr::FieldExpr(_) | eir::Expr::IndexExpr(_) => true,
            _ => false,
        }
    }

    fn report(&self, violation: Violation, node: &eir::Expr, code: Code) -> Code {
        diagnostics::error(
            violation.marker(),
            violation.describe(),
            self.eir_sem.location(node),
        );
        code!(violation.marker(), "(", code, ")")
    }

    /// A method that changes a `String` that is not a variable or a field (`strings`).
    pub(super) fn report_string_mutation(&self, node: &eir::Expr, code: Code) -> Code {
        self.report(Violation::WriteThroughValueTypeRef, node, code)
    }

    /// `&mut place` of a C# value type (A1). `ref_expr` is the `&mut` expression.
    pub(super) fn check_mut_ref_creation(
        &self,
        ref_expr: &eir::RefExpr,
        expr: &eir::Expr,
        code: Code,
    ) -> Code {
        let place = ref_expr.expr();
        if let Some(ty) = self.eir_sem.type_of_expr_opt(expr)
            && let Some(pointee) = Self::mut_ref_pointee(&ty.original)
            && self.is_cs_value_type(&pointee)
            && self.is_place_expr(place)
        {
            self.report(Violation::MutRefToValueType, expr, code)
        } else if self.eir_sem.type_of_expr_opt(expr).is_some_and(|ty| Self::mut_ref_pointee(&ty.original).is_some()) {
            self.check_immutable_borrow(place, expr, code)
        } else {
            code
        }
    }

    /// An argument (the receiver of a `&mut self` method) borrowed `&mut` by autoref (A1).
    pub(super) fn check_autoref_mut(&self, arg: &eir::Expr, code: Code) -> Code {
        if let Some(ty) = self.eir_sem.type_of_expr_opt(arg)
            && let Some(adjusted) = &ty.adjusted
            && let Some(pointee) = Self::mut_ref_pointee(adjusted)
            && pointee == ty.original
            && self.is_cs_value_type(&pointee)
            && self.is_place_expr(arg)
        {
            self.report(Violation::MutRefToValueType, arg, code)
        } else if self.eir_sem.type_of_expr_opt(arg)
            .and_then(|ty| ty.adjusted)
            .is_some_and(|adjusted| Self::mut_ref_pointee(&adjusted).is_some())
        {
            self.check_immutable_borrow(arg, arg, code)
        } else {
            code
        }
    }

    /// The violation of writing into `place` (A2 and B), the left-hand side of an assignment.
    fn place_write_violation(&self, place: &eir::Expr) -> Option<Violation> {
        // the type the place is in: written through a `&mut` or directly
        let container = |ty: Type<'db>| match Self::mut_ref_pointee(&ty) {
            Some(pointee) if self.is_cs_value_type(&pointee) => {
                Some(Violation::WriteThroughValueTypeRef)
            }
            Some(pointee) if self.is_immutable_type(&pointee) => Some(Violation::ImmutableMutation),
            Some(pointee) if self.is_shared_copy_type(&pointee) => {
                Some(Violation::SharedCopyMutation)
            }
            Some(_) => None,
            None if self.is_immutable_type(&ty) => Some(Violation::ImmutableMutation),
            None if self.is_shared_copy_type(&ty) => Some(Violation::SharedCopyMutation),
            None => None,
        };
        match place {
            eir::Expr::FieldExpr(field) => {
                let base = field.expr();
                let base_ty = self.eir_sem.type_of_expr_opt(base)?.original;
                container(base_ty).or_else(|| self.place_write_violation(base))
            }
            // an element of a `Vec` in an immutable value
            eir::Expr::IndexExpr(index) => self
                .place_write_violation(index.base())
                .filter(|v| matches!(v, Violation::ImmutableMutation)),
            eir::Expr::PrefixExpr(deref) if deref.op_kind() == UnaryOp::Deref => {
                let ty = self.eir_sem.type_of_expr_opt(deref.expr())?.original;
                let pointee = Self::mut_ref_pointee(&ty)?;
                if self.is_cs_value_type(&pointee) {
                    Some(Violation::WriteThroughValueTypeRef)
                } else if self.is_immutable_type(&pointee) {
                    Some(Violation::ImmutableMutation)
                } else if self.is_shared_copy_type(&pointee) {
                    Some(Violation::SharedCopyMutation)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Reports a `&mut` to a place in an `r2cs_immutable` value (a field of it, or in one):
    /// `&mut x.f`, the `&mut self` of a method of it, `mem::replace(&mut x.f, ..)`, and the
    /// changes of a `String` field.
    pub(super) fn check_immutable_borrow(&self, place: &eir::Expr, node: &eir::Expr, code: Code) -> Code {
        match self.place_write_violation(place) {
            Some(violation @ Violation::ImmutableMutation) if matches!(place, eir::Expr::FieldExpr(_) | eir::Expr::IndexExpr(_)) => {
                self.report(violation, node, code)
            }
            _ => code,
        }
    }

    /// An assignment (`=` or `op=`) to `place` (A2 and B).
    pub(super) fn check_place_write(
        &self,
        place: &eir::Expr,
        assignment: &eir::Expr,
        code: Code,
    ) -> Code {
        match self.place_write_violation(place) {
            Some(violation) => self.report(violation, assignment, code),
            None => code,
        }
    }

    /// A `ref mut` binding (explicit or by match ergonomics) to a C# value type (A1). Returns the
    /// marker to declare the binding with instead of `var`.
    pub(super) fn ref_mut_binding_violation(&self, pat: &eir::IdentPat) -> Option<&'static str> {
        let Some(hir::BindingMode::Ref(hir::Mutability::Mut)) = self.eir_sem.binding_mode_of(pat)
        else {
            return None;
        };
        let binding = self.eir_sem.binding_of(pat)?;
        let pointee = Self::mut_ref_pointee(&self.eir_sem.binding_ty(binding))?;
        if !self.is_cs_value_type(&pointee) {
            return None;
        }
        let marker = "r2cs_unsupported_ref_mut_binding_to_value_type";
        diagnostics::error(
            marker,
            "a `ref mut` binding to a C# value type is a copy of the value",
            self.eir_sem.location(pat),
        );
        Some(marker)
    }
}
