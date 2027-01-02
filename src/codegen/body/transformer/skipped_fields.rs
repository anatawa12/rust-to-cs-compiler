use crate::codegen::body::eir::*;
use crate::codegen::item_exclusion::is_skipped_field;
use itertools::Either;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer removes the statements of a derived impl (the `serialize_field` of serde's
    /// `Serialize`) that use a field with `r2cs_skip`: the class does not have the field.
    pub struct SkippedFields;
);

impl MutatingEirVisitor for SkippedFields<'_, '_> {
    type Break = Infallible;

    fn visit_block_expr(&mut self, block: &mut BlockExpr) -> ControlFlow<Self::Break> {
        if self.eir_sem.is_in_derive(block) {
            block.as_mut().statements.retain(|stmt| match stmt {
                Stmt::ExprStmt(stmt) => !self.uses_skipped_field(&mut stmt.as_mut().expr),
                _ => true,
            });
        }
        block.accept_children_mut(self)
    }
}

impl SkippedFields<'_, '_> {
    fn uses_skipped_field(&self, expr: &mut Expr) -> bool {
        let mut finder = Finder { transformer: self };
        finder.visit_expr(expr).is_break()
    }
}

struct Finder<'a, 'g, 'db> {
    transformer: &'a SkippedFields<'g, 'db>,
}

impl MutatingEirVisitor for Finder<'_, '_, '_> {
    type Break = ();

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        if let Expr::FieldExpr(field) = expr
            && let Some(Either::Left(field)) = self.transformer.eir_sem.resolve_field(field)
            && is_skipped_field(field, self.transformer.db)
        {
            return ControlFlow::Break(());
        }
        expr.accept_children_mut(self)
    }
}
