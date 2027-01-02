//! `str`, `String`, `OsStr`, `Path` etc., and the `Box` and `Cow` of them are the C# `string`.
//!
//! A `string` is immutable, so the methods that change a `String` are assignments to its variable or
//! field: `s.push_str(x)` is `s += x`. A `&mut String` cannot be represented (see `value_semantics`).

use super::*;

impl<'g, 'db> EirEmitter<'g, 'db> {
    pub(super) fn is_string(&self, ty: &Type<'db>) -> bool {
        ty.as_adt().is_some_and(|adt| self.cg.is_string_adt(adt))
    }

    /// Whether the values of the type (without references) are a C# `string` with the operators and
    /// the `Display` of the string. Paths are not: they are equal by their components.
    pub(super) fn is_cs_string(&self, ty: &Type<'db>) -> bool {
        if ty.is_str() {
            return true;
        }
        if let Some(adt) = ty.as_adt()
            && self.cg.is_string_adt(adt)
        {
            return !matches!(
                self.cg.adt_name_cs(adt).as_str(),
                "crt_Std.mod_Path.s_Path" | "crt_Std.mod_Path.s_PathBuf"
            );
        }
        let items = &self.cg.lang_items;
        match ty.as_adt_with_args() {
            Some((adt, args)) if [items.OwnedBox().map(hir::Adt::from), items.Cow().map(Into::into)].contains(&Some(adt)) => {
                // the first argument of `Cow` is a lifetime (`None`)
                args.iter().flatten().next().is_some_and(|arg| self.is_cs_string(arg))
            }
            _ => false,
        }
    }

    fn is_alloc_string(&self, ty: &Type<'db>) -> bool {
        ty.as_adt().is_some_and(|adt| self.cg.is_alloc_string(adt))
    }

    /// The receiver of a method that takes a string by `ref` (`takes_ref_string`): a variable, a
    /// field, or the `self` of another such method.
    pub(super) fn emit_ref_string(&self, arg: &eir::Expr) -> Code {
        let place = match arg {
            eir::Expr::RefExpr(ref_expr) => ref_expr.expr(),
            _ => arg,
        };
        let is_ref_self = || {
            matches!(self.cs_type, CsFunctionType::Extension)
                && matches!(place, eir::Expr::PathExpr(path)
                    if self.eir_sem.resolve_path_binding(path.path()).is_some_and(|b| matches!(b, Binding::Local(l) if l.is_self(self.db))))
        };
        let code = code!("ref ", self.emit_expr_str_ast(place));
        let is_place = matches!(place, eir::Expr::PathExpr(_) | eir::Expr::FieldExpr(_))
            && (self.eir_sem.type_of_expr_opt(place))
                .is_some_and(|ty| self.is_string(&ty.original) || is_ref_self());
        if is_place { self.check_immutable_borrow(place, arg, code) } else { self.report_string_mutation(arg, code) }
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
                None if self.is_alloc_string(&i.self_ty(db)) => None,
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
        if !self.is_alloc_string(&Self::strip_references(ty.original.clone())) {
            return None;
        }
        // a variable or a field of the type itself, not one behind a `&mut String`
        let place = self.is_alloc_string(&ty.original)
            && matches!(receiver, eir::Expr::PathExpr(_) | eir::Expr::FieldExpr(_));
        let code = code!(self.emit_expr_str_ast(receiver), " ", op, " ", value());
        let code = if statement { code } else { code!("(", code, ")") };
        Some(if place {
            self.check_immutable_borrow(receiver, expr, code)
        } else {
            self.report_string_mutation(expr, code)
        })
    }
}
