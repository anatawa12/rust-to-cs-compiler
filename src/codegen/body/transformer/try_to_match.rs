use crate::codegen::body::eir::*;
use crate::codegen::simple_extensions::*;
use hir::sym;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer lowers `expr?` on `Result` and `Option` to `match` and `return`:
    ///
    /// ```text
    /// match expr { Ok(val) => val, Err(err) => return Err(From::from(err)) }
    /// match expr { Some(val) => val, None => return None }
    /// ```
    ///
    /// `From::from` is omitted when the error types are the same.
    /// `?` on other types, or outside a function body, is kept as is.
    pub struct TryToMatch;
);

/// The return type of the innermost function, closure or async block, for `return`.
struct TryToMatchImpl<'a, 'db> {
    transformer: &'a TryToMatch<'a, 'db>,
    returning: Vec<hir::Type<'db>>,
}

impl MutatingEirVisitor for TryToMatch<'_, '_> {
    type Break = Infallible;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        let Some(def) = self.eir_sem.to_def(&*f) else {
            return ControlFlow::Continue(());
        };
        let returning = (def.async_ret_type(self.db)).unwrap_or_else(|| def.ret_ty(self.db));
        let mut lowering = TryToMatchImpl {
            transformer: self,
            returning: vec![returning],
        };
        if let Some(body) = &mut f.as_mut().body {
            lowering.unwrap_rewrapped(body.as_mut().tail_expr.as_mut());
        }
        f.accept_children_mut(&mut lowering)
    }
}

impl<'db> MutatingEirVisitor for TryToMatchImpl<'_, 'db> {
    type Break = Infallible;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        match expr {
            Expr::ReturnExpr(return_expr) => self.unwrap_rewrapped(return_expr.as_mut().expr.as_mut()),
            Expr::ClosureExpr(closure) => self.unwrap_rewrapped(Some(&mut closure.as_mut().body)),
            Expr::BlockExpr(block) if matches!(block.modifier(), Some(BlockModifier::Async)) => {
                self.unwrap_rewrapped(block.as_mut().tail_expr.as_mut())
            }
            _ => {}
        }

        let returning = self.returning_of(expr);
        let pushed = returning.is_some();
        self.returning.extend(returning);
        expr.accept_children_mut(self)?;
        if pushed {
            self.returning.pop();
        }

        if let Expr::TryExpr(_) = expr
            && let Some(lowered) = self.lower_try(expr)
        {
            *expr = lowered;
        }
        ControlFlow::Continue(())
    }
}

impl<'db> TryToMatchImpl<'_, 'db> {
    /// `Ok(e?)` (`Some(e?)`) that is the returned value is `e` when it has the type of the whole:
    /// the error is returned as it is (`Ok(__DeserializeWith { value: f(d)? })` of serde_derive,
    /// with the wrapper as its value). Elsewhere the `?` returns where `e` would go on.
    fn unwrap_rewrapped(&self, returned: Option<&mut Expr>) {
        let Some(expr) = returned else { return };
        if !self.is_rewrapped_try(expr) {
            match expr {
                Expr::BlockExpr(block) if block.modifier().is_none() => {
                    self.unwrap_rewrapped(block.as_mut().tail_expr.as_mut())
                }
                Expr::IfExpr(if_expr) => self.unwrap_rewrapped_if(if_expr),
                Expr::MatchExpr(match_expr) => {
                    for arm in match_expr.as_mut().match_arm_list.as_mut().arms.as_mut() {
                        self.unwrap_rewrapped(Some(&mut arm.as_mut().expr));
                    }
                }
                _ => {}
            }
            return;
        }
        replace_node!(
            expr as Expr::CallExpr(call_expr) = {
                let arg = call_expr.into_inner().arg_list.into_inner().args.into_iter().next().unwrap();
                let arg = match arg {
                    Expr::RecordExpr(record) => (record.into_inner().record_expr_field_list.into_inner().fields)
                        .into_iter()
                        .find(|field| field.field_name().is_some_and(|name| name.text() == "value"))
                        .unwrap()
                        .into_inner()
                        .expr,
                    arg => arg,
                };
                let Expr::TryExpr(try_expr) = arg else { unreachable!() };
                try_expr.into_inner().expr
            }
        );
    }

    fn unwrap_rewrapped_if(&self, if_expr: &mut IfExpr) {
        let node = if_expr.as_mut();
        self.unwrap_rewrapped(node.then_branch.as_mut().tail_expr.as_mut());
        match &mut node.else_branch {
            Some(ElseBranch::Block(block)) => self.unwrap_rewrapped(block.as_mut().tail_expr.as_mut()),
            Some(ElseBranch::IfExpr(inner)) => self.unwrap_rewrapped_if(inner),
            None => {}
        }
    }

    /// `Ok(e?)` or `Some(e?)`, where `e` has the type of the whole.
    fn is_rewrapped_try(&self, expr: &Expr) -> bool {
        let t = self.transformer;
        let lang = t.lang_items;
        let Expr::CallExpr(call_expr) = expr else { return false };
        let Expr::PathExpr(path) = call_expr.expr() else { return false };
        let Some(hir::PathResolution::Def(hir::ModuleDef::EnumVariant(variant))) = t.eir_sem.resolve_path(path.path())
        else {
            return false;
        };
        if Some(variant) != lang.ResultOk() && Some(variant) != lang.OptionSome() {
            return false;
        }
        let args = call_expr.arg_list().args().collect::<Vec<_>>();
        let [arg] = args.as_slice() else { return false };
        // the wrapper of serde_derive is its value (see `serde_deserialize_with`)
        let arg = match arg {
            Expr::RecordExpr(record)
                if let Some(hir::Variant::Struct(s)) = t.eir_sem.resolve_variant(record)
                    && crate::codegen::serde_deserialize_with::is_deserialize_with_wrapper(s, t.db) =>
            {
                let fields = record.record_expr_field_list().fields().collect::<Vec<_>>();
                let Some(value) = fields.iter().find(|field| field.field_name().is_some_and(|name| name.text() == "value"))
                else {
                    return false;
                };
                value.expr()
            }
            arg => arg,
        };
        let Expr::TryExpr(try_expr) = arg else { return false };
        let (Some(whole), Some(inner)) =
            (t.eir_sem.type_of_expr_opt(expr), t.eir_sem.type_of_expr_opt(try_expr.expr()))
        else {
            return false;
        };
        // a `?` that converts the error (`From::from`) is not one
        whole.original == inner.original
            || t.rust_type_to_cs(&whole.original) == t.rust_type_to_cs(&inner.original)
    }

    /// The return type inside the expression, if it introduces a new body for `return`.
    fn returning_of(&self, expr: &Expr) -> Option<hir::Type<'db>> {
        let t = self.transformer;
        match expr {
            Expr::ClosureExpr(_) => {
                // the FnOnce::Output projection may stay unnormalized: ask the closure signature
                let ty = t.eir_sem.type_of_expr_opt(expr)?.original;
                Some(ty.as_callable(t.db)?.return_type(t.db))
            }
            Expr::BlockExpr(block) if matches!(block.modifier(), Some(BlockModifier::Async)) => t
                .eir_sem
                .type_of_expr_opt(expr)?
                .adjusted()
                .future_output(t.db),
            _ => None,
        }
    }

    /// `f().ok()?` of a call that throws, which `Results` made `try { Some(f()) } catch (e) {
    /// None }`: `try { f() } catch (e) { return None }`.
    fn lower_try_of_ok(
        &self,
        b: &SyntheticBuilder<'_, 'db>,
        inner: &Expr,
        returned_none: Expr,
        output: hir::Type<'db>,
    ) -> Option<Expr> {
        let t = self.transformer;
        let is_variant = |path: &Expr, variant: Option<hir::EnumVariant>| {
            let Expr::PathExpr(path) = path else { return false };
            matches!(t.eir_sem.resolve_path(path.path()),
                Some(hir::PathResolution::Def(hir::ModuleDef::EnumVariant(v))) if Some(v) == variant)
        };
        let Expr::TryCatchExpr(try_catch) = inner else { return None };
        let handled = try_catch.handler().tail_expr()?;
        let Expr::CallExpr(some) = try_catch.try_block().tail_expr()? else { return None };
        if !is_variant(handled, t.lang_items.OptionNone())
            || try_catch.handler().statements().next().is_some()
            || !is_variant(some.expr(), t.lang_items.OptionSome())
        {
            return None;
        }
        let mut try_block = try_catch.try_block().clone();
        let Some(Expr::CallExpr(some)) = try_block.as_mut().tail_expr.take() else { unreachable!() };
        try_block.as_mut().tail_expr = some.into_inner().arg_list.into_inner().args.into_iter().next();
        let error = t.eir_sem.synthetic(try_catch.error()).ty?;
        let handler = b.block(vec![], Some(b.return_expr(Some(returned_none))));
        Some(b.try_catch(try_block, error, try_catch.pat().clone(), handler, output))
    }

    fn lower_try(&self, expr: &Expr) -> Option<Expr> {
        let t = self.transformer;
        let db = t.db;
        let lang = t.lang_items;
        let Expr::TryExpr(try_expr) = expr else {
            return None;
        };
        let returning = self.returning.last()?;
        let output_ty = t.eir_sem.type_of_expr_opt(expr)?.original;
        let scrutinee_ty = t.eir_sem.type_of_expr_opt(try_expr.expr())?.original;
        let (adt, args) = scrutinee_ty.as_adt_with_args()?;
        let origin = match expr.node_info() {
            NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
            _ => None,
        };
        let b = SyntheticBuilder::new(&t.eir_sem, origin);
        let variant =
            |v: hir::EnumVariant| hir::PathResolution::Def(hir::ModuleDef::EnumVariant(v));

        let (ok_variant, err_variant, err_pat, err_value) =
            if Some(adt) == lang.Result().map(Into::into) {
                let err_ty = args.into_iter().nth(1)??;
                let (returning_adt, returning_args) = returning.as_adt_with_args()?;
                if Some(returning_adt) != lang.Result().map(Into::into) {
                    return None;
                }
                let returning_err_ty = returning_args.into_iter().nth(1)??;

                let (err_pat, err) = b.binding_pat("err", err_ty.clone());
                let mut err_value = b.binding_expr(err);
                // the return type may have unnormalized projections such as `Self::Err`:
                // compare in C# as `Into::into` omission does
                if err_ty != returning_err_ty
                    && t.rust_type_to_cs(&err_ty) != t.rust_type_to_cs(&returning_err_ty)
                {
                    let from = lang.From()?.function(db, sym::from)?;
                    let from = b.path_expr(
                        hir::PathResolution::Def(hir::ModuleDef::Function(from)),
                        Some(vec![returning_err_ty.clone(), err_ty]),
                        None,
                    );
                    err_value = b.call(from, vec![err_value], returning_err_ty);
                }
                let err_variant = lang.ResultErr()?;
                let err_value = b.call(
                    b.path_expr(variant(err_variant), None, None),
                    vec![err_value],
                    returning.clone(),
                );
                (lang.ResultOk()?, err_variant, vec![err_pat], err_value)
            } else if Some(adt) == lang.Option().map(Into::into) {
                let none = lang.OptionNone()?;
                let err_value = b.path_expr(variant(none), None, Some(returning.clone()));
                if let Some(lowered) = self.lower_try_of_ok(&b, try_expr.expr(), err_value.clone(), output_ty.clone()) {
                    return Some(lowered);
                }
                (lang.OptionSome()?, none, vec![], err_value)
            } else {
                return None;
            };

        let (val_pat, val) = b.binding_pat("val", output_ty.clone());
        let ok_arm = b.match_arm(
            b.tuple_struct_pat(variant(ok_variant), vec![val_pat], scrutinee_ty.clone()),
            b.binding_expr(val),
        );
        let err_pat = if err_pat.is_empty() {
            b.path_pat(variant(err_variant), scrutinee_ty.clone())
        } else {
            b.tuple_struct_pat(variant(err_variant), err_pat, scrutinee_ty.clone())
        };
        let err_arm = b.match_arm(err_pat, b.return_expr(Some(err_value)));

        Some(b.match_expr(try_expr.expr().clone(), vec![ok_arm, err_arm], output_ty))
    }
}
