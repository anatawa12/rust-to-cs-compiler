use crate::codegen::body::eir::*;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer makes the arm of each field in the `visit_map` of the visitor that
    /// serde_derive writes for a struct a call of `r2cs_serde::next_field` (`exstd/r2cs_serde`),
    /// which checks for a duplicate and reads the value:
    ///
    /// ```text
    /// __Field::__field0 => {
    ///     if Option::is_some(&__field0) {
    ///         return Err(<__A::Error as Error>::duplicate_field("name"));
    ///     }
    ///     __field0 = Some(MapAccess::next_value::<T>(&mut __map)?);
    /// }
    /// ```
    ///
    /// becomes `__Field::__field0 => next_field::<__A, T>(&mut __map, &__field0, "name")?`. A
    /// field with `deserialize_with` reads its wrapper (`{ struct __DeserializeWith ..; match
    /// next_value::<__DeserializeWith>(&mut __map) { Ok(w) => w.value, .. } }`), which is its
    /// value in C# (see `serde_deserialize_with`). Without the crate `r2cs_serde` in the crate
    /// graph, or in another shape, the arm is kept as is.
    pub struct SerdeVisitMap;
);

/// The parts of an arm.
struct FieldArm<'db> {
    /// `&mut __map`.
    map: Expr,
    /// `&__field0`.
    slot: Expr,
    /// `"name"`.
    name: Expr,
    /// The type of `__map`.
    map_ty: hir::Type<'db>,
    /// The type read (the wrapper of `deserialize_with`).
    value_ty: hir::Type<'db>,
    /// `__A::Error`.
    error_ty: hir::Type<'db>,
    /// `()`.
    unit_ty: hir::Type<'db>,
    /// The items of the wrapper of `deserialize_with` (`struct __DeserializeWith` and its impl),
    /// emitted from the body.
    items: Vec<Stmt>,
}

impl MutatingEirVisitor for SerdeVisitMap<'_, '_> {
    type Break = Infallible;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        let Some(def) = self.eir_sem.to_def(&*f) else {
            return ControlFlow::Continue(());
        };
        if !crate::codegen::item_exclusion::is_derived_struct_visitor_method(def, "visit_map", self.db)
            || self.r2cs_serde_function("next_field").is_none()
        {
            return ControlFlow::Continue(());
        }
        f.accept_children_mut(self)
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        if let Expr::BlockExpr(block) = &*expr
            && let Some(arm) = self.field_arm(block)
            && let Some(next_field) = self.r2cs_serde_function("next_field")
        {
            let db = self.db;
            let lang = self.lang_items;
            let origin = match expr.node_info() {
                NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
                _ => None,
            };
            let b = SyntheticBuilder::new(&self.eir_sem, origin);
            let result_ty = hir::Adt::Enum(lang.Result().unwrap())
                .ty(db)
                .instantiate(db, [arm.unit_ty.clone(), arm.error_ty]);
            let callee = b.path_expr(
                hir::PathResolution::Def(hir::ModuleDef::Function(next_field)),
                Some(vec![arm.map_ty, arm.value_ty]),
                None,
            );
            let call = b.call(callee, vec![arm.map, arm.slot, arm.name], result_ty);
            let read = b.try_expr(call, arm.unit_ty);
            *expr = if arm.items.is_empty() { read } else { b.block_expr(arm.items, Some(read)) };
            return ControlFlow::Continue(());
        }
        expr.accept_children_mut(self)
    }
}

impl<'db> SerdeVisitMap<'_, 'db> {
    /// The parts of the block, if it is an arm of a field (see the type).
    fn field_arm(&self, block: &BlockExpr) -> Option<FieldArm<'db>> {
        let sem = &self.eir_sem;
        if block.modifier().is_some() || block.tail_expr().is_some() {
            return None;
        }
        let statements = block.statements().collect::<Vec<_>>();
        let [Stmt::ExprStmt(check), Stmt::ExprStmt(assign)] = statements.as_slice() else {
            return None;
        };

        // if Option::is_some(&__field0) { return Err(<__A::Error as Error>::duplicate_field("name")); }
        let Expr::IfExpr(check) = check.expr() else { return None };
        if check.else_branch().is_some() {
            return None;
        }
        let unit_ty = sem.type_of_expr_opt(&Expr::IfExpr(check.clone()))?.original;
        let [slot] = self.call_of(check.condition(), "is_some")?;
        let then_statements = check.then_branch().statements().collect::<Vec<_>>();
        let returned = match (then_statements.as_slice(), check.then_branch().tail_expr()) {
            ([Stmt::ExprStmt(stmt)], None) => stmt.expr(),
            ([], Some(tail)) => tail,
            _ => return None,
        };
        let Expr::ReturnExpr(returned) = returned else { return None };
        let [error] = self.call_of(returned.expr()?, "Err")?;
        let [name] = self.call_of(error, "duplicate_field")?;
        if !matches!(name, Expr::Literal(_)) {
            return None;
        }

        // __field0 = Some(next_value::<T>(&mut __map)?) (or the wrapper of `deserialize_with`)
        let Expr::BinExpr(assign) = assign.expr() else { return None };
        if assign.op_kind() != (BinaryOp::Assignment { op: None }) {
            return None;
        }
        let Expr::PathExpr(_) = assign.lhs() else { return None };
        let [value] = self.call_of(assign.rhs(), "Some")?;
        let mut items = vec![];
        let next_value = match value {
            Expr::TryExpr(try_expr) => try_expr.expr(),
            // { struct __DeserializeWith ..; match next_value::<__DeserializeWith>(&mut __map) { .. } }
            Expr::BlockExpr(wrapper) => {
                let Some(Expr::MatchExpr(read)) = wrapper.tail_expr() else { return None };
                if !wrapper.statements().all(|stmt| matches!(stmt, Stmt::Item(_))) {
                    return None;
                }
                items = wrapper.statements().cloned().collect();
                read.expr()
            }
            _ => return None,
        };
        let [map] = self.call_of(next_value, "next_value")?;
        let (_, args) = sem.type_of_expr_opt(next_value)?.original.as_adt_with_args()?;
        let mut args = args.into_iter();
        let value_ty = args.next()??;
        let error_ty = args.next()??;
        let (map_ty, _) = sem.type_of_expr_opt(map)?.original.as_reference()?;
        Some(FieldArm {
            map: map.clone(),
            slot: slot.clone(),
            name: name.clone(),
            map_ty,
            value_ty,
            error_ty,
            unit_ty,
            items,
        })
    }

    /// The arguments of the call, if it is a call of a function or a tuple variant of the name.
    fn call_of<'e, const N: usize>(&self, expr: &'e Expr, name: &str) -> Option<[&'e Expr; N]> {
        let Expr::CallExpr(call) = expr else { return None };
        let Expr::PathExpr(path) = call.expr() else { return None };
        let resolved = match self.eir_sem.resolve_path(path.path())? {
            hir::PathResolution::Def(hir::ModuleDef::Function(f)) => f.name(self.db),
            hir::PathResolution::Def(hir::ModuleDef::EnumVariant(v)) => v.name(self.db),
            _ => return None,
        };
        if resolved.as_str() != name {
            return None;
        }
        call.arg_list().args().collect::<Vec<_>>().try_into().ok()
    }
}
