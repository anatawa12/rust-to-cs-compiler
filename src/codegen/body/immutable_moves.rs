//! Moves out of `r2cs_immutable` values, which are shared by their clones: a field (or an element
//! of a field) is only borrowed, never used by value, so that the owner of a clone cannot change
//! it. `value_semantics` reports the writes and the `&mut` borrows.
//!
//! Values that cannot be changed can be used: `Copy` values, strings and values of immutable
//! types. `Option` cannot, even a `Copy` one: its C# class is changed by `take` etc.

use crate::codegen::body::eir::*;
use crate::codegen::{CodeGenerator, diagnostics, item_exclusion};
use ide_db::FxHashSet;
use std::convert::Infallible;
use std::ops::ControlFlow;

const ID: &str = "r2cs_unsupported_move_out_of_immutable";

/// Reports the moves in the code, and returns the marker to write into the output if there are.
pub fn check(cg: &CodeGenerator, node: &mut impl EirNode) -> Option<&'static str> {
    let mut checker = Checker { cg, borrowed: FxHashSet::default(), found: false };
    let ControlFlow::Continue(()) = node.accept_mut(&mut checker);
    checker.found.then_some(ID)
}

struct Checker<'a, 'db> {
    cg: &'a CodeGenerator<'db>,
    /// The expressions that their parent only borrows
    borrowed: FxHashSet<*const Expr>,
    found: bool,
}

impl<'db> Checker<'_, 'db> {
    fn report(&mut self, location: String) {
        self.found = true;
        diagnostics::error(
            ID,
            "a value in an `r2cs_immutable` value is shared by its clones, so it is only borrowed",
            location,
        );
    }

    fn type_of(&self, expr: &Expr) -> Option<hir::Type<'db>> {
        Some(self.cg.eir_sem.type_of_expr_opt(expr)?.original)
    }

    fn is_immutable(&self, ty: &hir::Type<'db>) -> bool {
        let mut ty = ty.clone();
        while let Some((inner, _)) = ty.as_reference() {
            ty = inner;
        }
        ty.as_adt().is_some_and(|adt| item_exclusion::is_immutable(adt, self.cg.db))
    }

    /// Whether the use of the value by value gives away something that can be changed.
    fn moves(&self, ty: &hir::Type<'db>) -> bool {
        let db = self.cg.db;
        let option = self.cg.lang_items.Option().map(hir::Adt::from);
        let Some((adt, args)) = ty.as_adt_with_args() else {
            // `str` is the C# string
            return !ty.is_str() && self.cg.lang_items.Copy().is_some_and(|copy| !ty.impls_trait(db, copy, &[]));
        };
        if Some(adt) == option {
            return true;
        }
        if item_exclusion::is_immutable(adt, db) || self.cg.is_string_adt(adt) {
            return false;
        }
        if self.cg.lang_items.OwnedBox().map(hir::Adt::from) == Some(adt) {
            return args.iter().flatten().next().is_some_and(|arg| self.moves(arg));
        }
        self.cg.lang_items.Copy().is_some_and(|copy| !ty.impls_trait(db, copy, &[]))
    }

    /// A field of an immutable value, or a place in one.
    fn in_immutable(&self, expr: &Expr) -> bool {
        let base = match expr {
            Expr::FieldExpr(field) => {
                if self.type_of(field.expr()).is_some_and(|ty| self.is_immutable(&ty)) {
                    return true;
                }
                field.expr()
            }
            Expr::IndexExpr(index) => index.base(),
            Expr::PrefixExpr(deref) if deref.op_kind() == UnaryOp::Deref => deref.expr(),
            _ => return false,
        };
        self.in_immutable(base)
    }

    fn borrow(&mut self, expr: &Expr) {
        self.borrowed.insert(expr);
    }

    /// Whether the pattern binds a value that is given away by value.
    fn pat_moves(&self, pat: &mut Pat) -> bool {
        struct Bindings<'a, 'b, 'db>(&'a Checker<'b, 'db>);
        impl MutatingEirVisitor for Bindings<'_, '_, '_> {
            type Break = ();
            fn visit_pat(&mut self, pat: &mut Pat) -> ControlFlow<()> {
                let sem = &self.0.cg.eir_sem;
                if let Pat::IdentPat(ident) = pat
                    && let Some(binding) = sem.binding_of(ident)
                {
                    let ty = sem.binding_ty(binding);
                    let by_value = !matches!(sem.binding_mode_of(ident), Some(hir::BindingMode::Ref(_)));
                    if by_value && self.0.moves(&ty) {
                        return ControlFlow::Break(());
                    }
                }
                pat.accept_children_mut(self)
            }
        }
        Bindings(self).visit_pat(pat).is_break()
    }

    /// `match x.f { .. }`, `let y = x.f` etc.: a borrow if the patterns bind nothing by value.
    fn scrutinee<'p>(&mut self, expr: &Expr, pats: impl IntoIterator<Item = &'p mut Pat>) {
        if !pats.into_iter().any(|pat| self.pat_moves(pat)) {
            self.borrow(expr);
        }
    }
}

impl MutatingEirVisitor for Checker<'_, '_> {
    type Break = Infallible;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        if matches!(expr, Expr::FieldExpr(_) | Expr::IndexExpr(_))
            && !self.borrowed.contains(&(expr as *const Expr))
            && self.in_immutable(expr)
            && let Some(ty) = self.cg.eir_sem.type_of_expr_opt(expr)
            // not borrowed by autoref
            && !ty.adjusted.as_ref().is_some_and(|adjusted| adjusted.is_reference() && !ty.original.is_reference())
            && self.moves(&ty.original)
        {
            let location = self.cg.eir_sem.location(expr);
            self.report(location);
        }
        match expr {
            Expr::RefExpr(e) => self.borrow(e.expr()),
            Expr::FieldExpr(e) => self.borrow(e.expr()),
            Expr::IndexExpr(e) => self.borrow(e.base()),
            Expr::PrefixExpr(e) if e.op_kind() == UnaryOp::Deref => self.borrow(e.expr()),
            Expr::BinExpr(e) => match e.op_kind() {
                BinaryOp::CmpOp(_) => {
                    self.borrow(e.lhs());
                    self.borrow(e.rhs());
                }
                // reported by `value_semantics`
                BinaryOp::Assignment { .. } => self.borrow(e.lhs()),
                _ => {}
            },
            // the arguments of `format!` etc.
            Expr::CallExpr(e)
                if matches!(e.expr(), Expr::PathExpr(path) if matches!(
                    path.path(),
                    Path::BuiltinItem(BuiltinItem::DisplayStr | BuiltinItem::DebugStr)
                )) =>
            {
                for arg in e.arg_list().args() {
                    self.borrow(arg);
                }
            }
            Expr::LetExpr(e) => {
                let e = e.as_mut();
                self.scrutinee(&e.expr, [&mut e.pat]);
            }
            Expr::MatchExpr(e) => {
                let e = e.as_mut();
                let arms = e.match_arm_list.as_mut().arms.iter_mut();
                self.scrutinee(&e.expr, arms.map(|arm| &mut arm.as_mut().pat));
            }
            _ => {}
        }
        expr.accept_children_mut(self)
    }

    fn visit_stmt(&mut self, stmt: &mut Stmt) -> ControlFlow<Self::Break> {
        if let Stmt::LetStmt(stmt) = stmt {
            let stmt = stmt.as_mut();
            if let Some(initializer) = &stmt.initializer {
                self.scrutinee(initializer, [&mut stmt.pat]);
            }
        }
        stmt.accept_children_mut(self)
    }

    /// The bindings in the patterns of immutable types: `let Frozen { items, .. } = x`. `ref mut`
    /// would borrow them `&mut`.
    fn visit_pat(&mut self, pat: &mut Pat) -> ControlFlow<Self::Break> {
        if matches!(pat, Pat::RecordPat(_) | Pat::TupleStructPat(_))
            && let Some(ty) = self.cg.eir_sem.type_of_pat(pat)
            && self.is_immutable(&ty.original)
            && (self.pat_moves(pat) || self.binds_ref_mut(pat))
        {
            let location = self.cg.eir_sem.location(pat);
            self.report(location);
        }
        pat.accept_children_mut(self)
    }
}

impl Checker<'_, '_> {
    fn binds_ref_mut(&self, pat: &mut Pat) -> bool {
        struct Finder<'a, 'b, 'db>(&'a Checker<'b, 'db>);
        impl MutatingEirVisitor for Finder<'_, '_, '_> {
            type Break = ();
            fn visit_pat(&mut self, pat: &mut Pat) -> ControlFlow<()> {
                if let Pat::IdentPat(ident) = pat
                    && let Some(hir::BindingMode::Ref(hir::Mutability::Mut)) = self.0.cg.eir_sem.binding_mode_of(ident)
                {
                    return ControlFlow::Break(());
                }
                pat.accept_children_mut(self)
            }
        }
        Finder(self).visit_pat(pat).is_break()
    }
}
