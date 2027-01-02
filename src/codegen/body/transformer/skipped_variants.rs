use crate::codegen::body::eir::*;
use crate::codegen::item_exclusion::is_skipped_variant;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer removes the `match` arms (and the alternatives of the or patterns) that
    /// only match a variant with `r2cs_skip`: the variant has no class, and nothing makes it.
    pub struct SkippedVariants;
);

impl MutatingEirVisitor for SkippedVariants<'_, '_> {
    type Break = Infallible;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        if let Expr::MatchExpr(match_expr) = expr {
            (match_expr.as_mut().match_arm_list.as_mut().arms).retain(|arm| self.prune(&mut arm.as_mut().pat));
        }
        expr.accept_children_mut(self)
    }
}

impl SkippedVariants<'_, '_> {
    /// Removes the alternatives that cannot match. Returns whether the pattern still can.
    fn prune(&self, pat: &mut Pat) -> bool {
        let variant = match pat {
            Pat::PathPat(p) => self.eir_sem.resolve_pattern_path(p.path()),
            Pat::TupleStructPat(p) => self.eir_sem.resolve_pattern_path(p.path()),
            Pat::RecordPat(p) => self.eir_sem.resolve_pattern_path(p.path()),
            Pat::IdentPat(p) => self.eir_sem.resolve_bind_pat_to_const(p).map(hir::PathResolution::Def),
            _ => None,
        };
        if let Some(hir::PathResolution::Def(hir::ModuleDef::EnumVariant(v))) = variant
            && is_skipped_variant(v, self.db)
        {
            return false;
        }
        let possible = match pat {
            Pat::OrPat(p) => {
                let pats = &mut p.as_mut().pats;
                pats.retain(|pat| self.prune(pat));
                !pats.as_mut().is_empty()
            }
            Pat::IdentPat(p) => p.as_mut().pat.as_mut().is_none_or(|pat| self.prune(pat)),
            Pat::RefPat(p) => self.prune(&mut p.as_mut().pat),
            Pat::TuplePat(p) => p.as_mut().fields.as_mut().iter_mut().all(|pat| self.prune(pat)),
            Pat::TupleStructPat(p) => p.as_mut().fields.as_mut().iter_mut().all(|pat| self.prune(pat)),
            Pat::RecordPat(p) => (p.as_mut().record_pat_field_list.as_mut().fields.as_mut().iter_mut())
                .all(|field| self.prune(&mut field.as_mut().pat)),
            _ => true,
        };
        if let Pat::OrPat(p) = pat
            && let [_] = p.as_mut().pats.as_mut()
        {
            let only = p.as_mut().pats.as_mut()[0].clone();
            *pat = only;
        }
        possible
    }
}
