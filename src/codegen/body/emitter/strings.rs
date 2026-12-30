//! `str`, `String`, `Box<str>` and `Cow<str>` are the C# `string`.
//!
//! A `string` is immutable, so the methods that change a `String` are assignments to its variable or
//! field: `s.push_str(x)` is `s += x`. A `&mut String` cannot be represented (see `value_semantics`).

use super::*;

impl<'g, 'db> EirEmitter<'g, 'db> {
    pub(super) fn is_string(&self, ty: &Type<'db>) -> bool {
        ty.as_adt().is_some_and(|adt| self.cg.is_string_adt(adt))
    }

    /// Whether the values of the type (without references) are a C# `string` with the operators and
    /// the `Display` of the string.
    pub(super) fn is_cs_string(&self, ty: &Type<'db>) -> bool {
        if ty.is_str() || self.is_string(ty) {
            return true;
        }
        let items = &self.cg.lang_items;
        match ty.as_adt_with_args() {
            Some((adt, args)) if [items.OwnedBox().map(hir::Adt::from), items.Cow().map(Into::into)].contains(&Some(adt)) => {
                // the first argument of `Cow` is a lifetime (`None`)
                args.iter().flatten().next().is_some_and(|arg| arg.is_str())
            }
            _ => false,
        }
    }

    /// A call of a method that changes a `String`, as an assignment, and `to_string` of a string,
    /// which is the string itself.
    pub(super) fn emit_string_method(
        &self,
        f: hir::Function,
        args: &[&eir::Expr],
        expr: &eir::Expr,
        statement: bool,
    ) -> Option<Code> {
        let db = self.db;
        let mut receiver = *args.first()?;
        let name = f.name(db);
        let trait_name = |t: hir::Trait| self.cg.trait_itf_cs(t);
        let of_trait = match hir::HasContainer::container(&f, db) {
            hir::ItemContainer::Trait(t) => Some(trait_name(t)),
            hir::ItemContainer::Impl(i) => match i.trait_(db) {
                Some(t) => Some(trait_name(t)),
                None if self.is_string(&i.self_ty(db)) => None,
                None => return None,
            },
            _ => return None,
        };
        if of_trait.as_deref() == Some("crt_Alloc.mod_String.t_ToString") && name.as_str() == "to_string" {
            let ty = Self::strip_references(self.eir_sem.type_of_expr_opt(receiver)?.original);
            return self.is_cs_string(&ty).then(|| self.emit_expr_str_ast(receiver));
        }
        let value = || self.emit_expr_str_ast(args[1]);
        let (op, value): (_, &dyn Fn() -> Code) = match (of_trait.as_deref(), name.as_str()) {
            (None, "push_str") | (Some("crt_Core.mod_Fmt.t_Write"), "write_str" | "write_fmt") => {
                ("+=", &|| self.emit_adjusted(value(), self.eir_sem.type_of_expr(args[1]), || "push_str".into()))
            }
            (None, "push") | (Some("crt_Core.mod_Fmt.t_Write"), "write_char") => {
                ("+=", &|| code!(value(), ".ToString()"))
            }
            (None, "clear") => ("=", &|| "\"\"".into()),
            _ => return None,
        };
        // `String::push_str(&mut s, ..)`
        if let eir::Expr::RefExpr(ref_expr) = receiver {
            receiver = ref_expr.expr();
        }
        let ty = self.eir_sem.type_of_expr_opt(receiver)?;
        if !self.is_string(&Self::strip_references(ty.original.clone())) {
            return None;
        }
        // a variable or a field of the type itself, not one behind a `&mut String`
        let place = self.is_string(&ty.original)
            && matches!(receiver, eir::Expr::PathExpr(_) | eir::Expr::FieldExpr(_));
        let code = code!(self.emit_expr_str_ast(receiver), " ", op, " ", value());
        let code = if statement { code } else { code!("(", code, ")") };
        Some(if place { code } else { self.report_string_mutation(expr, code) })
    }
}
