//! Drop: values whose C# objects hold something to release (files, ...) are `IDisposable`, and the
//! body emitter disposes them where Rust drops them (see `body::transformer::drop_scopes`).
//!
//! Memory is left to the GC: only the following types are disposed.
//!
//! - an ADT of the crate with `impl Drop`: the class runs `drop` in `Dispose`
//! - a type implementing a trait with `r2cs_disposable` (the interface extends `IDisposable`),
//!   including type parameters, associated types and `dyn` of the trait
//! - a struct holding one of them by value (not of core / alloc / std, whose containers own their
//!   elements by pointer): its `Dispose` disposes the fields
//! - `Box` or `Pin` of one of them (`Pin<&mut T>` of `pin!` borrows T, so it is not disposed)
//! - an ADT with `r2cs_disposable` and `r2cs_cs_type` of an `IDisposable` (tokio's `File`, a
//!   `FileStream`)
//!
//! `futures::io::AsyncRead` is always disposable, like a trait with `r2cs_disposable`.

use super::*;
use hir::Type;

impl<'db> CodeGenerator<'db> {
    /// Whether a value of the type is disposed (C# `IDisposable`) when Rust drops it.
    pub fn needs_dispose(&self, ty: &Type<'db>) -> bool {
        self.needs_dispose_impl(ty, 0)
    }

    fn needs_dispose_impl(&self, ty: &Type<'db>, depth: usize) -> bool {
        let db = self.db;
        // a recursive struct reaches here through `Box`
        if depth > 16 || ty.is_reference() || ty.is_raw_ptr() || ty.contains_unknown() {
            return false;
        }
        // `Pin<P>` is disposed as P: `Pin<Box<T>>` owns T, `Pin<&mut T>` (of `pin!`) borrows it.
        // Pin<P> implements AsyncRead etc. when P's target does, but it is not the owner.
        if let Some((adt, args)) = ty.as_adt_with_args()
            && (Some(adt) == self.lang_items.OwnedBox().map(Into::into)
                || Some(adt) == self.lang_items.Pin().map(Into::into))
        {
            return (args.into_iter().flatten().next())
                .is_some_and(|inner| self.needs_dispose_impl(&inner, depth + 1));
        }
        if let Some(adt) = ty.as_adt()
            && item_exclusion::has_attr(adt, "r2cs_disposable", db)
        {
            return true;
        }
        if (ty.applicable_inherent_traits(db)).any(|t| self.disposable_traits.contains(&t)) {
            return true;
        }
        if (self.disposable_traits.iter()).any(|&t| ty.impls_trait(db, t, &[])) {
            return true;
        }
        // `impl Trait`, e.g. the `impl AsyncRead + Send` an async trait method returns
        if let Some(traits) = ty.as_impl_traits_with_params(db)
            && (traits.iter()).any(|&(t, _)| {
                self.disposable_traits.contains(&t)
                    || (t.all_supertraits(db).iter()).any(|t| self.disposable_traits.contains(t))
            })
        {
            return true;
        }
        let Some(adt) = ty.as_adt() else {
            return false;
        };
        if adt.module(db).krate(db) == self.krate && self.has_drop_impl(ty) {
            return true;
        }
        matches!(adt, hir::Adt::Struct(_))
            && !adt.module(db).krate(db).is_builtin(db)
            && (ty.fields(db).iter()).any(|(_, field)| self.needs_dispose_impl(field, depth + 1))
    }

    fn has_drop_impl(&self, ty: &Type<'db>) -> bool {
        (self.lang_items.Drop()).is_some_and(|drop| ty.impls_trait(self.db, drop, &[]))
    }

    /// A tuple or enum (`Option`, `Result`, ...) that is not disposed itself but holds a value to
    /// dispose: a binding of it cannot be disposed, so it must be destructured.
    pub fn holds_disposable(&self, ty: &Type<'db>) -> bool {
        if ty.is_tuple() {
            return (ty.tuple_fields(self.db).iter())
                .any(|field| self.needs_dispose(field) || self.holds_disposable(field));
        }
        matches!(ty.as_adt(), Some(hir::Adt::Enum(_)))
            && !self.needs_dispose(ty)
            && (ty.type_arguments()).any(|arg| self.needs_dispose(&arg) || self.holds_disposable(&arg))
    }

    /// Whether the class of the ADT is `IDisposable`.
    pub(super) fn class_needs_dispose(&self, adt: hir::Adt) -> bool {
        let ty = adt.ty(self.db);
        self.has_drop_impl(&ty)
            || (self.disposable_traits.iter()).any(|&t| ty.impls_trait(self.db, t, &[]))
            || self.disposed_fields(adt).next().is_some()
    }

    /// The fields the `Dispose` of the struct disposes, in the declaration (Rust drop) order.
    fn disposed_fields(&self, adt: hir::Adt) -> impl Iterator<Item = hir::Field> {
        let fields = match adt {
            hir::Adt::Struct(s) => s.fields(self.db),
            _ => Vec::new(),
        };
        (fields.into_iter()).filter(|&field| {
            !super::item_exclusion::is_skipped_field(field, self.db) && self.needs_dispose(&field.ty(self.db))
        })
    }

    /// The `Dispose` of the class. It runs once: `drop(x)` disposes early, and the end of the scope
    /// disposes again.
    pub(super) fn emit_dispose(&self, out: &mut Code, adt: hir::Adt, impls: &[hir::Impl]) {
        let db = self.db;
        let drop_fn = (impls.iter())
            .filter(|impl_| impl_.trait_(db).is_some() && impl_.trait_(db) == self.lang_items.Drop())
            .flat_map(|impl_| impl_.items(db))
            .find_map(|item| item.as_function());
        out.wln("private bool r2cs_disposed;");
        out.wln("public void Dispose()");
        out.open_brace();
        out.wln("if (this.r2cs_disposed) return;");
        out.wln("this.r2cs_disposed = true;");
        if let Some(drop_fn) = drop_fn {
            out.wln(format!("this.{}();", self.function_name(drop_fn)));
        }
        for field in self.disposed_fields(adt) {
            out.wln(format!(
                "this.{}.Dispose();",
                names::field_name(field.name(db).as_str())
            ));
        }
        out.close_brace();
    }
}
