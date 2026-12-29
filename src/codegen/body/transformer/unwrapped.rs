use crate::codegen::body::eir::*;
use crate::codegen::diagnostics;
use crate::codegen::simple_extensions::*;
use crate::new_eir_node;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer converts the bodies and the calls of the `r2cs_unwrapped` functions, which
    /// return the value of the `Ok` in C# (see `CodeGenerator::is_unwrapped`):
    ///
    /// - In the body of such a function, a returned `Ok(value)` is `value`, and `Err(error)` throws
    ///   the error.
    /// - `f(..)?`, and `match f(..) { Ok(val) => .., Err(err) => .. }` (`tri!` of serde), of a call of
    ///   such a function are the call, without the arm of the error.
    ///
    /// What remains (another expression returned as the `Result`, a call used as a `Result`) is
    /// reported.
    pub struct Unwrapped;
);

impl MutatingEirVisitor for Unwrapped<'_, '_> {
    type Break = Infallible;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        if let Some(def) = self.eir_sem.to_def(&*f)
            && self.is_unwrapped(def)
            && let Some(body) = &mut f.as_mut().body
        {
            let _ = body.accept_children_mut(&mut Returns { transformer: self });
            self.returned_block(body);
        }
        f.accept_children_mut(self)
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        match expr {
            Expr::TryExpr(try_expr) if self.unwrapped_call(try_expr.expr()).is_some() => {
                replace_node!(expr as Expr::TryExpr(try_expr) = try_expr.into_inner().expr);
                self.unwrap_call(expr);
            }
            Expr::MatchExpr(match_expr) if self.unwrapped_call(match_expr.expr()).is_some() => {
                if let Some(value) = self.value_arm(match_expr) {
                    replace_node!(expr as Expr::MatchExpr(match_expr) = match_expr.into_inner().expr);
                    self.unwrap_call(expr);
                    if let Some((pat, value)) = value {
                        let b = self.builder(expr);
                        let call = super::take_eir(expr);
                        *expr = b.block_expr(vec![b.let_stmt(pat, call)], Some(value));
                    }
                }
            }
            _ => {}
        }
        if let Some(name) = self.unwrapped_call(expr) {
            diagnostics::error(
                "r2cs_unsupported_unwrapped_result",
                format!("the `Result` of `{name}` (`r2cs_unwrapped`) is used other than by `?`"),
                self.eir_sem.location(expr),
            );
        }
        expr.accept_children_mut(self)
    }
}

impl<'db> Unwrapped<'_, 'db> {
    fn builder(&self, expr: &Expr) -> SyntheticBuilder<'_, 'db> {
        let origin = match expr.node_info() {
            NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
            NodeInfo::Synthetic(id) => self.eir_sem.synthetic(id).origin,
            NodeInfo::None => None,
        };
        SyntheticBuilder::new(&self.eir_sem, origin)
    }

    /// The name of the function, if the expression is a call of an unwrapped function whose type is
    /// still the `Result`.
    fn unwrapped_call(&self, expr: &Expr) -> Option<String> {
        let Expr::CallExpr(call) = expr else { return None };
        let Expr::PathExpr(path) = call.expr() else { return None };
        let Some(hir::PathResolution::Def(hir::ModuleDef::Function(f))) = self.eir_sem.resolve_path(path.path()) else {
            return None;
        };
        if !self.is_unwrapped(f) || self.ok_type(&self.eir_sem.type_of_expr_opt(expr)?.original).is_none() {
            return None;
        }
        Some(f.name(self.db).as_str().to_string())
    }

    /// Gives the call the type of the value.
    fn unwrap_call(&self, expr: &mut Expr) {
        let ty = self.eir_sem.type_of_expr(expr).original;
        let ty = self.ok_type(&ty).unwrap();
        let b = self.builder(expr);
        replace_node!(
            expr as Expr::CallExpr(call) = {
                let call = call.into_inner();
                b.call(call.expr, call.arg_list.into_inner().args.into_vec(), ty)
            }
        );
    }

    /// The pattern of the value and the expression of the `Ok` arm, of a match of an `Ok` and an `Err`
    /// arm. The inner is None if the match is just the value (`Ok(val) => val`).
    #[allow(clippy::type_complexity)]
    fn value_arm(&self, match_expr: &MatchExpr) -> Option<Option<(Pat, Expr)>> {
        let arms = match_expr.match_arm_list();
        let [ok, err] = arms.arms().collect::<Vec<_>>().try_into().ok()?;
        let field_of = |arm: &MatchArm, variant| {
            let Pat::TupleStructPat(pat) = arm.pat() else { return None };
            let resolved = self.eir_sem.resolve_pattern_path(pat.path())?;
            (arm.guard().is_none() && Some(resolved) == Option::map(variant, |v| variant_def(v)))
                .then(|| pat.fields().next().cloned())
                .flatten()
        };
        let pat = field_of(ok, self.lang_items.ResultOk())?;
        field_of(err, self.lang_items.ResultErr())?;
        let is_value = matches!((&pat, ok.expr()), (Pat::IdentPat(pat), Expr::PathExpr(path))
            if self.eir_sem.binding_of(pat).is_some()
                && self.eir_sem.binding_of(pat) == self.eir_sem.resolve_path_binding(path.path()));
        Some((!is_value).then(|| (pat, ok.expr().clone())))
    }

    fn returned_block(&self, block: &mut BlockExpr) {
        if let Some(tail) = &mut block.as_mut().tail_expr {
            self.returned(tail);
        }
    }

    /// Converts an expression whose value is returned.
    fn returned(&self, expr: &mut Expr) {
        match expr {
            Expr::BlockExpr(block) if matches!(block.modifier(), None | Some(BlockModifier::Unsafe)) => {
                return self.returned_block(block);
            }
            Expr::MacroStmts(stmts) => {
                if let Some(tail) = &mut stmts.as_mut().tail_expr {
                    self.returned(tail);
                }
                return;
            }
            Expr::IfExpr(if_expr) => {
                let mut if_expr = if_expr;
                loop {
                    let node = if_expr.as_mut();
                    self.returned_block(&mut node.then_branch);
                    match &mut node.else_branch {
                        Some(ElseBranch::IfExpr(inner)) => if_expr = inner,
                        Some(ElseBranch::Block(block)) => return self.returned_block(block),
                        None => return,
                    }
                }
            }
            // `match f(..) { Ok(val) => val, .. }` is converted as a call
            Expr::MatchExpr(match_expr) => {
                for arm in match_expr.as_mut().match_arm_list.as_mut().arms.iter_mut() {
                    self.returned(&mut arm.as_mut().expr);
                }
                return;
            }
            Expr::ReturnExpr(_) => return,
            _ if self.eir_sem.is_divergent(expr) => return,
            _ if self.unwrapped_call(expr).is_some() => return self.unwrap_call(expr),
            Expr::CallExpr(call)
                if let Expr::PathExpr(path) = call.expr()
                    && let Some(resolution) = self.eir_sem.resolve_path(path.path()) =>
            {
                let lang = self.lang_items;
                let is_ok = Some(resolution.clone()) == lang.ResultOk().map(variant_def);
                let is_err = Some(resolution) == lang.ResultErr().map(variant_def);
                if is_ok || is_err {
                    replace_node!(
                        expr as Expr::CallExpr(call) = {
                            let node_info = NodeInfo::None;
                            let value = call.into_inner().arg_list.into_inner().args.into_iter().next().unwrap();
                            if is_ok {
                                value
                            } else {
                                Expr::PanicExpr(new_eir_node!(PanicExpr { message: value, thrown: true, node_info }))
                            }
                        }
                    );
                    return;
                }
            }
            _ => {}
        }
        diagnostics::error(
            "r2cs_unsupported_unwrapped_result",
            "a `Result` other than `Ok(..)`, `Err(..)` and a call of an `r2cs_unwrapped` function is returned from one",
            self.eir_sem.location(expr),
        );
    }
}

fn variant_def<'db>(variant: hir::EnumVariant) -> hir::PathResolution<'db> {
    hir::PathResolution::Def(hir::ModuleDef::EnumVariant(variant))
}

/// Converts the values of the `return`s of the function.
struct Returns<'a, 'g, 'db> {
    transformer: &'a Unwrapped<'g, 'db>,
}

impl MutatingEirVisitor for Returns<'_, '_, '_> {
    type Break = Infallible;

    // the `return`s in them are of other functions
    fn visit_fn(&mut self, _: &mut Fn) -> ControlFlow<Self::Break> {
        ControlFlow::Continue(())
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        match expr {
            Expr::ClosureExpr(_) => return ControlFlow::Continue(()),
            Expr::BlockExpr(block) if matches!(block.modifier(), Some(BlockModifier::Async)) => {
                return ControlFlow::Continue(());
            }
            // the error arm goes with the conversion of the call
            Expr::MatchExpr(match_expr)
                if self.transformer.unwrapped_call(match_expr.expr()).is_some()
                    && self.transformer.value_arm(match_expr).is_some() =>
            {
                return match_expr.as_mut().expr.accept_mut(self);
            }
            Expr::ReturnExpr(return_expr) => {
                if let Some(value) = &mut return_expr.as_mut().expr {
                    self.transformer.returned(value);
                }
            }
            _ => {}
        }
        expr.accept_children_mut(self)
    }
}
