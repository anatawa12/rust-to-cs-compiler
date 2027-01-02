use crate::codegen::body::eir::*;
use crate::new_eir_node;
use crate::codegen::body::transformer::needs_statement_form;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer writes the methods of `Option` that take a closure literal as `match`,
    /// which is smaller than a C# delegate:
    ///
    /// ```text
    /// o.map(|p| body)                 // match o { Some(p) => Some(body), None => None }
    /// o.map(|p| body).unwrap_or(d)    // match o { Some(p) => body, None => d }
    /// ```
    ///
    /// and `and_then`, `is_some_and`, `is_none_or` and `map_or` likewise. A closure whose body
    /// returns from it (`return`, `?`) or has statements is kept, and so is a `d` of
    /// `unwrap_or` and `map_or` that does more than reading a value, which is evaluated even
    /// for `Some`.
    pub struct OptionClosures;
);

impl MutatingEirVisitor for OptionClosures<'_, '_> {
    type Break = Infallible;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        // the outer method first: `map(..).unwrap_or(..)` is one `match`
        if let Some(lowered) = self.lower(expr) {
            *expr = lowered;
        }
        expr.accept_children_mut(self)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Method {
    Map,
    AndThen,
    IsSomeAnd,
    IsNoneOr,
    MapOr,
    UnwrapOr,
}

impl<'db> OptionClosures<'_, 'db> {
    /// The method of `Option` that the expression calls, with the receiver first.
    fn method<'e>(&self, expr: &'e Expr) -> Option<(Method, Vec<&'e Expr>)> {
        let db = self.db;
        let Expr::CallExpr(call) = expr else { return None };
        let Expr::PathExpr(path) = call.expr() else { return None };
        let hir::PathResolution::Def(hir::ModuleDef::Function(f)) = self.eir_sem.resolve_path(path.path())? else {
            return None;
        };
        let hir::ItemContainer::Impl(impl_) = hir::HasContainer::container(&f, db) else { return None };
        if impl_.trait_(db).is_some() || impl_.self_ty(db).as_adt() != self.lang_items.Option().map(Into::into) {
            return None;
        }
        let method = match f.name(db).as_str() {
            "map" => Method::Map,
            "and_then" => Method::AndThen,
            "is_some_and" => Method::IsSomeAnd,
            "is_none_or" => Method::IsNoneOr,
            "map_or" => Method::MapOr,
            "unwrap_or" => Method::UnwrapOr,
            _ => return None,
        };
        Some((method, call.arg_list().args().collect()))
    }

    /// The parameter and the body of a closure that can be written in place.
    fn closure(&self, expr: &Expr) -> Option<(Pat, Expr)> {
        let Expr::ClosureExpr(closure) = expr else { return None };
        if closure.async_token() {
            return None;
        }
        let mut params = closure.param_list().params();
        let (Some(param), None) = (params.next(), params.next()) else { return None };
        let mut body = closure.body().clone();
        while let Expr::BlockExpr(block) = &body
            && block.modifier().is_none()
            && block.statements().next().is_none()
            && let Some(tail) = block.tail_expr()
        {
            body = tail.clone();
        }
        if matches!(body, Expr::BlockExpr(_)) || needs_statement_form(&body) || returns(&mut body) {
            return None;
        }
        Some((param.pat().clone(), body))
    }

    /// Reading a value, which can be done only when it is used.
    fn is_value(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Literal(_) => true,
            Expr::PathExpr(_) => true,
            Expr::RefExpr(e) => self.is_value(e.expr()),
            Expr::FieldExpr(e) => self.is_value(e.expr()),
            _ => false,
        }
    }

    fn lower(&self, expr: &Expr) -> Option<Expr> {
        let (method, args) = self.method(expr)?;
        let (method, receiver, function, default) = match (method, args.as_slice()) {
            (Method::Map, [receiver, f]) => (method, *receiver, *f, None),
            (Method::AndThen | Method::IsSomeAnd | Method::IsNoneOr, [receiver, f]) => (method, *receiver, *f, None),
            (Method::MapOr, [receiver, default, f]) => (method, *receiver, *f, Some(*default)),
            (Method::UnwrapOr, [map, default]) => match self.method(map)? {
                (Method::Map, map) if map.len() == 2 => (method, map[0], map[1], Some(*default)),
                _ => return None,
            },
            _ => return None,
        };
        if default.is_some_and(|default| !self.is_value(default)) {
            return None;
        }
        let (pat, body) = self.closure(function)?;

        let info = self.eir_sem.type_of_expr_opt(expr)?;
        // the coercion of the result would be lost
        if info.adjusted.is_some() {
            return None;
        }
        let ty = info.original;
        let receiver_info = self.eir_sem.type_of_expr_opt(receiver)?;
        let receiver_ty = receiver_info.adjusted.unwrap_or(receiver_info.original);
        let lang = self.lang_items;
        let b = SyntheticBuilder::new(&self.eir_sem, None);
        let some = hir::PathResolution::Def(lang.OptionSome()?.into());
        let none = hir::PathResolution::Def(lang.OptionNone()?.into());
        // the type argument of the result, for `map` and `and_then`
        let output = || ty.type_arguments().next();
        let none_value = || {
            Some(b.path_expr(none, Some(vec![output()?]), Some(ty.clone())))
        };
        let bool_value = |value: bool| {
            Expr::RawCodeExpr(new_eir_node!(RawCodeExpr {
                code: code!(if value { "true" } else { "false" }),
                divergent: false,
                node_info: b.info(ty.clone()),
            }))
        };
        let (on_some, on_none) = match method {
            Method::Map => {
                let callee = b.path_expr(some, Some(vec![output()?]), None);
                (b.call(callee, vec![body], ty.clone()), none_value()?)
            }
            Method::AndThen => (body, none_value()?),
            Method::IsSomeAnd => (body, bool_value(false)),
            Method::IsNoneOr => (body, bool_value(true)),
            Method::MapOr | Method::UnwrapOr => (body, default?.clone()),
        };
        let some_pat = b.tuple_struct_pat(some, vec![pat], receiver_ty.clone());
        // `_` rather than `None`, for which C# would add a throwing arm
        let none_pat = Pat::WildcardPat(new_eir_node!(WildcardPat { node_info: b.info(receiver_ty) }));
        let arms = vec![b.match_arm(some_pat, on_some), b.match_arm(none_pat, on_none)];
        Some(b.match_expr(receiver.clone(), arms, ty))
    }
}

/// Whether the body of a closure returns from it.
fn returns(body: &mut Expr) -> bool {
    struct Finder;
    impl MutatingEirVisitor for Finder {
        type Break = ();

        fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
            match expr {
                Expr::ReturnExpr(_) | Expr::TryExpr(_) => ControlFlow::Break(()),
                Expr::ClosureExpr(_) => ControlFlow::Continue(()),
                _ => expr.accept_children_mut(self),
            }
        }
    }
    Finder.visit_expr(body).is_break()
}
