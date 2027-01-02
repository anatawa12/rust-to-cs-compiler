use hir::HasContainer;
use crate::codegen::item_exclusion::is_ok_variant;
use crate::codegen::CodeGenerator;
use crate::codegen::errors::CsError;
use crate::codegen::body::eir::*;
use crate::codegen::simple_extensions::*;
use hir::sym;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer converts the bodies and the calls of the functions that throw their errors
    /// in C# (see `CodeGenerator::throws`): a function declared to return `Result<T, E>` returns
    /// the `T`, and throws the `E`. A `Result` anywhere else (a variable, a field, the value of a
    /// closure or of an async block, a type argument) is a value of `Result` in C# too, and is
    /// converted at the boundary.
    ///
    /// In the body of such a function, the returned `Ok(value)` is `value`, and `Err(error)` throws
    /// the error. Another `Result` value `r` is `Unwrap(r)` (see `ResultConv`).
    ///
    /// A call `f()` of such a function is, with `try` for `TryCatchExpr`:
    ///
    /// - `f()?`: `f()`, or `try { f() } catch (e) { throw From::from(e) }` if the types of the errors
    ///   are not the same.
    /// - `f().map_err(g)?`: `try { f() } catch (e) { throw g(e) }`.
    /// - `match f() { Ok(p) => a, Err(q) => b }` (also `if let` and `let .. else`): `try { f() } catch
    ///   (q) { b }` if `a` is the value. If `b` leaves, `let p = try { f() } catch (q) { b }; a`.
    ///   If neither, `'l: { let p = try { f() } catch (q) { break 'l b }; a }`.
    /// - `f().ok()`, `err()`, `unwrap()` and `unwrap_or(x)`: `try` whose handler is the value for the error.
    /// - `f().map(g)` and `f().map_ok(g).await` are a call that throws too: `g(f())`.
    /// - another use of the `Result`: `try { Ok(f()) } catch (e) { Err(e) }`.
    ///
    /// Only the call itself is in the `try`: the arguments that may throw are evaluated before it.
    ///
    /// In a closure or an async block of `Result`, `f()?` throws too, and the whole body is `try {
    /// body } catch (e) { Err(e) }`.
    pub struct Results;
);

/// What the innermost body (of a function, a closure or an async block) returns.
enum Body<'db> {
    /// The value of the `Ok`: the errors are thrown.
    Throws { error: hir::Type<'db> },
    /// A `Result` value. `throws` is set when something in the body throws the error, which the
    /// body catches as a whole.
    Value { result: hir::Type<'db>, error: hir::Type<'db>, throws: bool },
    /// Not a `Result`.
    Other,
}

impl MutatingEirVisitor for Results<'_, '_> {
    type Break = Infallible;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        let Some(def) = self.eir_sem.to_def(&*f) else {
            return ControlFlow::Continue(());
        };
        let db = self.db;
        let result = def.async_ret_type(db).unwrap_or_else(|| def.ret_ty(db));
        let mut converter = Converter { t: self, bodies: vec![], labels: 0 };
        if let Some(body) = &mut f.as_mut().body {
            if self.throws_in_returned_task(def) {
                converter.returned_task(body);
                converter.bodies.push(Body::Other);
                let _ = body.accept_mut(&mut converter);
            } else {
                match self.result_args(&result) {
                    Some((_, error)) if self.throws(def) => {
                        converter.bodies.push(Body::Throws { error });
                        converter.returned_block(body);
                        let _ = body.accept_mut(&mut converter);
                    }
                    Some(_) => converter.value_block(body, result),
                    None => {
                        converter.bodies.push(Body::Other);
                        let _ = body.accept_mut(&mut converter);
                    }
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        // a constant or a static
        let mut converter = Converter { t: self, bodies: vec![Body::Other], labels: 0 };
        converter.visit_expr(expr)
    }
}

/// The types of a call that throws.
pub(crate) struct ThrowingCall<'db> {
    result: hir::Type<'db>,
    ok: hir::Type<'db>,
    error: hir::Type<'db>,
}

impl<'db> CodeGenerator<'db> {
    /// `U8` of `u8` (up to `U64`), `NonZeroU8` of `NonZero<u8>`: the types `m_OkParse..` is written for.
    pub(crate) fn unsigned_parse_name(&self, ty: &hir::Type<'db>) -> Option<String> {
        let unsigned = |ty: &hir::Type<'db>| {
            let name = ty.as_builtin()?.name().as_str().to_string();
            matches!(name.as_str(), "u8" | "u16" | "u32" | "u64").then(|| name.to_uppercase())
        };
        if let Some((adt, args)) = ty.as_adt_with_args() {
            let non_zero = adt.name(self.db).as_str() == "NonZero";
            let name = non_zero.then(|| args.into_iter().next().flatten()).flatten();
            // the runtime has only `NonZeroU8Inner`
            return (unsigned(&name?)? == "U8").then(|| "NonZeroU8".to_string());
        }
        unsigned(ty)
    }

    /// The function of `r2cs_ok_variant` a call of a function calls: itself, or that of the impl
    /// for a method of a trait that makes `Self` (`ReleaseType::try_from(byte)`).
    pub(crate) fn ok_variant_function(&self, expr: &Expr, call: &ThrowingCall<'db>) -> Option<hir::Function> {
        let db = self.db;
        let Expr::CallExpr(call_expr) = expr else { return None };
        let f = self.throwing_callee(expr)?;
        if is_ok_variant(f, db) {
            return Some(f);
        }
        let hir::ItemContainer::Trait(trait_) = f.container(db) else { return None };
        let args = (call_expr.arg_list().args())
            .map(|arg| self.eir_sem.type_of_expr_opt(arg).map(|ty| ty.original))
            .collect::<Option<Vec<_>>>()?;
        (hir::Impl::all_for_type(db, call.ok.clone()).into_iter())
            .filter(|impl_| impl_.trait_(db) == Some(trait_))
            .flat_map(|impl_| impl_.items(db))
            .filter_map(|item| item.as_function())
            .find(|g| {
                g.name(db) == f.name(db)
                    && is_ok_variant(*g, db)
                    && (g.params_without_self(db).iter().map(|p| p.ty())).eq(args.iter())
            })
    }

    /// The function, if the expression is a call of a function that throws.
    fn throwing_callee(&self, expr: &Expr) -> Option<hir::Function> {
        let Expr::CallExpr(call) = expr else { return None };
        let Expr::PathExpr(path) = call.expr() else { return None };
        match self.eir_sem.resolve_path(path.path())? {
            hir::PathResolution::Def(hir::ModuleDef::Function(f)) if self.throws(f) => Some(f),
            _ => None,
        }
    }

    /// Whether the function that throws returns a task.
    fn returns_task(&self, f: hir::Function) -> bool {
        f.is_async(self.db) || self.throws_in_returned_task(f)
    }

    /// Whether the expression is a converted call that throws (or an `Unwrap`).
    pub(super) fn is_throwing_form(&self, expr: &Expr) -> bool {
        match expr {
            Expr::ResultConvExpr(conv) => conv.kind() == ResultConv::Unwrap,
            Expr::CallExpr(_) | Expr::AwaitExpr(_) => {
                matches!(expr.node_info(), NodeInfo::Synthetic(id) if self.eir_sem.synthetic(id).throws)
            }
            _ => false,
        }
    }

    /// The types, if the expression is a call (with its `await`) that throws, whose type is still
    /// the `Result`.
    fn throwing_call(&self, expr: &Expr) -> Option<ThrowingCall<'db>> {
        if self.is_throwing_form(expr) {
            return None;
        }
        if let Some(mapped) = self.mapped_call(expr) {
            let error = match mapped {
                MappedCall::Value(receiver) => self.throwing_call(receiver)?.error,
                MappedCall::Task(_) => {
                    self.result_args(&self.eir_sem.type_of_expr_opt(expr)?.original)?.1
                }
            };
            let result = self.eir_sem.type_of_expr_opt(expr)?.original;
            let (ok, _) = self.result_args(&result)?;
            return Some(ThrowingCall { result, ok, error });
        }
        let (call, awaited) = match expr {
            Expr::AwaitExpr(e) => (e.expr(), true),
            _ => (expr, false),
        };
        let f = self.throwing_callee(call)?;
        if self.returns_task(f) != awaited {
            return None;
        }
        let result = self.eir_sem.type_of_expr_opt(expr)?.original;
        let (ok, error) = self.result_args(&result)?;
        Some(ThrowingCall { result, ok, error })
    }

    /// `f().map(g)` or `f().map_ok(g).await` of a call that throws, with `g` that can be called on
    /// the value of the call in place.
    fn mapped_call<'e>(&self, expr: &'e Expr) -> Option<MappedCall<'e>> {
        let (call, awaited) = match expr {
            Expr::AwaitExpr(e) => (e.expr(), true),
            _ => (expr, false),
        };
        let Expr::CallExpr(call) = call else { return None };
        let Expr::PathExpr(path) = call.expr() else { return None };
        let hir::PathResolution::Def(hir::ModuleDef::Function(f)) = self.eir_sem.resolve_path(path.path())? else {
            return None;
        };
        let name = f.name(self.db);
        let container = hir::HasContainer::container(&f, self.db);
        let mut args = call.arg_list().args();
        match container {
            hir::ItemContainer::Impl(impl_)
                if !awaited
                    && name.as_str() == "map"
                    && impl_.trait_(self.db).is_none()
                    && self.ok_type(&impl_.self_ty(self.db)).is_some() =>
            {
                let receiver = args.next()?;
                (is_applicable(args.next()?) && self.throwing_call(receiver).is_some())
                    .then_some(MappedCall::Value(receiver))
            }
            hir::ItemContainer::Trait(trait_)
                if awaited && name.as_str() == "map_ok" && trait_.name(self.db).as_str() == "TryFutureExt" =>
            {
                let task = args.next()?;
                (is_applicable(args.next()?)
                    && self.throwing_callee(task).is_some_and(|f| self.returns_task(f)))
                .then_some(MappedCall::Task(task))
            }
            _ => None,
        }
    }

    fn is_same_cs_type(&self, a: &hir::Type<'db>, b: &hir::Type<'db>) -> bool {
        a == b || self.rust_type_to_cs(a) == self.rust_type_to_cs(b)
    }
}

/// See [`CodeGenerator::mapped_call`].
enum MappedCall<'e> {
    /// The receiver of `map`.
    Value(&'e Expr),
    /// The task of `map_ok`.
    Task(&'e Expr),
}

/// Whether the function can be applied to a value in place (see `Converter::apply`): a path, or a
/// closure whose body does not leave it.
fn is_applicable(function: &Expr) -> bool {
    match function {
        Expr::PathExpr(_) => true,
        Expr::ClosureExpr(closure) => {
            !closure.async_token()
                && matches!(closure.param_list().params().collect::<Vec<_>>()[..], [param]
                    if matches!(param.pat(), Pat::IdentPat(_) | Pat::WildcardPat(_)))
                && !contains(closure.body(), &mut |e| matches!(e, Expr::ReturnExpr(_) | Expr::TryExpr(_)))
        }
        _ => false,
    }
}

/// `throw error`, in the block if the error is one (the body of a closure of `map_err`).
fn throw<'db>(b: &SyntheticBuilder<'_, 'db>, error: Expr, ty: hir::Type<'db>) -> Expr {
    match error {
        Expr::BlockExpr(mut block) if block.modifier().is_none() && block.tail_expr().is_some() => {
            let block_node = block.as_mut();
            let tail = block_node.tail_expr.take().unwrap();
            block_node.tail_expr = Some(throw(b, tail, ty));
            Expr::BlockExpr(block)
        }
        error => b.throw_expr(error, ty),
    }
}

/// An arm of a match of a `Result`, by its variant.
struct Arm {
    /// The pattern of the field.
    pat: Pat,
    guard: Option<Expr>,
    expr: Expr,
}

struct Converter<'a, 'g, 'db> {
    t: &'a Results<'g, 'db>,
    bodies: Vec<Body<'db>>,
    /// The number of the labels made for the blocks of `match`es.
    labels: usize,
}

impl MutatingEirVisitor for Converter<'_, '_, '_> {
    type Break = Infallible;

    fn visit_stmt(&mut self, stmt: &mut Stmt) -> ControlFlow<Self::Break> {
        // `let Ok(p) = f() else { b };`
        if let Stmt::LetStmt(let_stmt) = stmt
            && let_stmt.let_else().is_some()
            && let Some(call) = let_stmt.initializer().and_then(|init| self.t.throwing_call(init))
            && let Some((true, field)) = self.variant_field(let_stmt.pat())
            && self.is_irrefutable(&field)
        {
            let let_stmt = let_stmt.as_mut();
            let init = super::take_eir(let_stmt.initializer.as_mut().unwrap());
            let else_block = let_stmt.let_else.take().unwrap().into_inner().block_expr;
            let b = self.builder(&init);
            let value = self.try_call(init, &call, self.wildcard(), Expr::BlockExpr(else_block), call.ok.clone());
            if call.ok.is_unit() {
                *stmt = b.expr_stmt(value);
            } else {
                let_stmt.pat = field;
                let_stmt.initializer = Some(value);
            }
        }
        // `let _ = f();`
        if let Stmt::LetStmt(let_stmt) = stmt
            && let Pat::WildcardPat(_) = let_stmt.pat()
            && let Some(call) = let_stmt.initializer().and_then(|init| self.t.throwing_call(init))
        {
            let init = super::take_eir(let_stmt.as_mut().initializer.as_mut().unwrap());
            let b = self.builder(&init);
            *stmt = b.expr_stmt(self.ignore_error(init, &call));
        }
        stmt.accept_children_mut(self)
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        let t = self.t;
        match expr {
            Expr::ClosureExpr(_) => {
                // the FnOnce::Output projection may stay unnormalized: ask the closure signature
                let output = (t.eir_sem.type_of_expr_opt(expr))
                    .and_then(|ty| Some(ty.original.as_callable(t.db)?.return_type(t.db)));
                let Expr::ClosureExpr(closure) = expr else { unreachable!() };
                let output = match closure.async_token() {
                    true => output.and_then(|output| output.future_output(t.db)),
                    false => output,
                };
                self.value_body(&mut closure.as_mut().body, output);
                return ControlFlow::Continue(());
            }
            Expr::BlockExpr(block) if matches!(block.modifier(), Some(BlockModifier::Async)) => {
                let output = (t.eir_sem.type_of_expr_opt(expr))
                    .and_then(|ty| ty.adjusted().future_output(t.db));
                let Expr::BlockExpr(block) = expr else { unreachable!() };
                match output {
                    Some(output) if t.result_args(&output).is_some() => self.value_block(block, output),
                    _ => {
                        self.bodies.push(Body::Other);
                        let _ = block.accept_children_mut(self);
                        self.bodies.pop();
                    }
                }
                return ControlFlow::Continue(());
            }
            Expr::ReturnExpr(return_expr) => {
                if let Some(Body::Throws { .. }) = self.bodies.last()
                    && let Some(value) = &mut return_expr.as_mut().expr
                {
                    self.returned(value);
                    // `return Err(e)`: the `throw` itself
                    if let Expr::PanicExpr(_) = value {
                        let value = super::take_eir(value);
                        *expr = value;
                    }
                }
            }
            Expr::TryExpr(_) => self.convert_try(expr),
            Expr::IfExpr(if_expr) => {
                if let Some(converted) = self.if_let_to_match(if_expr) {
                    *expr = converted;
                    return self.visit_expr(expr);
                }
                return self.visit_if_expr(if_expr);
            }
            Expr::MatchExpr(match_expr) => {
                if let Some(call) = t.throwing_call(match_expr.expr())
                    && let Some(converted) = self.convert_match(expr, &call)
                {
                    *expr = converted;
                    return self.visit_expr(expr);
                }
            }
            // `s.parse::<u8>().ok()`, `u8::from_str(s).ok()`: no exception for the error
            Expr::CallExpr(_)
                if let Some(receiver) = self.receiver_of(expr, "ok")
                    && let Some(call) = t.throwing_call(receiver)
                    && self.is_unsigned_parse(receiver, &call)
                    && let Some(ty) = t.eir_sem.type_of_expr_opt(expr) =>
            {
                let ty = ty.original;
                let receiver = self.take_receiver(expr);
                let b = self.builder(&receiver);
                let source = self.take_receiver(&mut { receiver });
                *expr = b.result_conv(ResultConv::ParseUnsigned, call.result.clone(), source, ty);
                return self.visit_expr(expr);
            }
            // `.ok()` of a function of `r2cs_ok_variant`
            Expr::CallExpr(_)
                if let Some(receiver) = self.receiver_of(expr, "ok")
                    && let Some(call) = t.throwing_call(receiver)
                    && t.ok_variant_function(receiver, &call).is_some()
                    && let Some(ty) = t.eir_sem.type_of_expr_opt(expr) =>
            {
                let ty = ty.original;
                let receiver = self.take_receiver(expr);
                let b = self.builder(&receiver);
                *expr = b.result_conv(ResultConv::OkVariant, call.result.clone(), receiver, ty);
                return ControlFlow::Continue(());
            }
            // `f().ok()`
            Expr::CallExpr(_)
                if let Some(receiver) = self.receiver_of(expr, "ok")
                    && let Some(call) = t.throwing_call(receiver)
                    && let Some(some) = t.lang_items.OptionSome()
                    && let Some(none) = t.lang_items.OptionNone()
                    && let Some(ty) = t.eir_sem.type_of_expr_opt(expr) =>
            {
                let ty = ty.original;
                let receiver = self.take_receiver(expr);
                let b = self.builder(&receiver);
                let none = b.path_expr(variant_def(none), None, Some(ty.clone()));
                *expr = self.try_call_mapped(receiver, &call, |value| b.call(b.path_expr(variant_def(some), None, None), vec![value], ty.clone()), self.wildcard(), none, ty.clone());
                return self.visit_expr(expr);
            }
            // `f().err()`
            Expr::CallExpr(_)
                if let Some(receiver) = self.receiver_of(expr, "err")
                    && let Some(call) = t.throwing_call(receiver)
                    && let Some(some) = t.lang_items.OptionSome()
                    && let Some(none) = t.lang_items.OptionNone()
                    && let Some(ty) = t.eir_sem.type_of_expr_opt(expr) =>
            {
                let ty = ty.original;
                let receiver = self.take_receiver(expr);
                let b = self.builder(&receiver);
                let (pat, binding) = b.binding_pat("err", call.error.clone());
                let handler =
                    b.call(b.path_expr(variant_def(some), None, None), vec![b.binding_expr(binding)], ty.clone());
                let none = b.path_expr(variant_def(none), None, Some(ty.clone()));
                let mut result = self.try_call(receiver, &call, pat, handler, ty);
                with_value(&b, &mut result, none);
                *expr = result;
                return self.visit_expr(expr);
            }
            // `f().unwrap()`
            Expr::CallExpr(_)
                if let Some(receiver) = self.receiver_of(expr, "unwrap")
                    && let Some(call) = t.throwing_call(receiver) =>
            {
                let receiver = self.take_receiver(expr);
                let b = self.builder(&receiver);
                let (pat, binding) = b.binding_pat("err", call.error.clone());
                let handler = b.unwrap_failed_expr(b.binding_expr(binding), call.error.clone());
                *expr = self.try_call(receiver, &call, pat, handler, call.ok.clone());
                return self.visit_expr(expr);
            }
            // `f().unwrap_or(value)`, whose value has no effect
            Expr::CallExpr(_)
                if let Some(receiver) = self.receiver_of(expr, "unwrap_or")
                    && let Some(call) = t.throwing_call(receiver)
                    && let Expr::CallExpr(call_expr) = &*expr
                    && matches!(call_expr.arg_list().args().nth(1), Some(Expr::Literal(_) | Expr::PathExpr(_))) =>
            {
                let (receiver, value) = self.take_receiver_and_argument(expr);
                *expr = self.try_call(receiver, &call, self.wildcard(), value, call.ok.clone());
                return self.visit_expr(expr);
            }
            // the task of the call as it is
            Expr::ResultConvExpr(conv)
                if conv.kind() == ResultConv::UnwrapTask
                    && t.throwing_callee(conv.expr()).is_some_and(|f| t.returns_task(f)) =>
            {
                replace_node!(expr as Expr::ResultConvExpr(conv) = conv.into_inner().expr);
                return expr.accept_children_mut(self);
            }
            _ => {}
        }

        // a call whose `Result` is used as a value
        if let Some(call) = t.throwing_call(expr) {
            let inner = super::take_eir(expr);
            *expr = self.result_value(inner, &call);
            return self.visit_expr(expr);
        }
        match expr {
            // the call in the `await` is not a task used as a value
            Expr::AwaitExpr(e) if t.throwing_callee(e.expr()).is_some_and(|f| t.returns_task(f)) => {
                e.as_mut().expr.accept_children_mut(self)
            }
            Expr::CallExpr(_)
                if t.throwing_callee(expr).is_some_and(|f| t.returns_task(f))
                    && let Some(info) = t.eir_sem.type_of_expr_opt(expr)
                    && let Some(result) = info.original.clone().future_output(t.db) =>
            {
                let _ = expr.accept_children_mut(self);
                let inner = super::take_eir(expr);
                let b = self.builder(&inner);
                *expr = b.result_conv(ResultConv::CatchTask, result, inner, info.original);
                ControlFlow::Continue(())
            }
            _ => expr.accept_children_mut(self),
        }
    }

    fn visit_if_expr(&mut self, if_expr: &mut IfExpr) -> ControlFlow<Self::Break> {
        // `else if let Ok(p) = f()`: `else { match .. }`
        let node = if_expr.as_mut();
        if let Some(ElseBranch::IfExpr(inner)) = &mut node.else_branch
            && let Some(converted) = self.if_let_to_match(inner)
        {
            let b = SyntheticBuilder::new(&self.t.eir_sem, None);
            node.else_branch = Some(ElseBranch::Block(b.block(vec![], Some(converted))));
        }
        if_expr.accept_children_mut(self)
    }
}

impl<'a, 'db> Converter<'a, '_, 'db> {
    fn builder(&self, expr: &Expr) -> SyntheticBuilder<'a, 'db> {
        let t = self.t;
        let origin = match expr.node_info() {
            NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
            NodeInfo::Synthetic(id) => t.eir_sem.synthetic(id).origin,
            NodeInfo::None => None,
        };
        SyntheticBuilder::new(&t.eir_sem, origin)
    }

    fn wildcard(&self) -> Pat {
        <Pat as super::ReplaceDefault>::replace_default()
    }

    // --- the bodies

    /// Converts the body of a closure of the type.
    fn value_body(&mut self, body: &mut Expr, output: Option<hir::Type<'db>>) {
        let Some((output, error)) = output.and_then(|output| {
            let error = self.t.result_args(&output)?.1;
            Some((output, error))
        }) else {
            self.bodies.push(Body::Other);
            let _ = self.visit_expr(body);
            self.bodies.pop();
            return;
        };
        self.bodies.push(Body::Value { result: output.clone(), error: error.clone(), throws: false });
        let _ = self.visit_expr(body);
        if let Some(Body::Value { throws: true, .. }) = self.bodies.pop() {
            let inner = super::take_eir(body);
            *body = self.catch_as_value(inner, output, error);
        }
    }

    /// Converts the block of a body of the `Result` type.
    fn value_block(&mut self, block: &mut BlockExpr, output: hir::Type<'db>) {
        let error = self.t.result_args(&output).unwrap().1;
        self.bodies.push(Body::Value { result: output.clone(), error: error.clone(), throws: false });
        let _ = block.accept_children_mut(self);
        if let Some(Body::Value { throws: true, .. }) = self.bodies.pop() {
            let b = SyntheticBuilder::new(&self.t.eir_sem, None);
            let block = block.as_mut();
            let inner = b.block_expr(super::take_eir(&mut block.statements).into_vec(), block.tail_expr.take());
            block.tail_expr = Some(self.catch_as_value(inner, output, error));
        }
    }

    /// `try { body } catch (e) { Err(e) }`.
    fn catch_as_value(&self, body: Expr, result: hir::Type<'db>, error: hir::Type<'db>) -> Expr {
        let b = self.builder(&body);
        let body = match body {
            Expr::BlockExpr(block) if block.modifier().is_none() => block,
            body => b.block(vec![], Some(body)),
        };
        let (pat, binding) = b.binding_pat("err", error.clone());
        let handler = b.block(vec![], Some(self.err_value(&b, b.binding_expr(binding), &result)));
        b.try_catch(body, error, pat, handler, result)
    }

    fn err_value(&self, b: &SyntheticBuilder<'_, 'db>, error: Expr, result: &hir::Type<'db>) -> Expr {
        let err = self.t.lang_items.ResultErr().unwrap();
        b.call(b.path_expr(variant_def(err), None, None), vec![error], result.clone())
    }

    /// Converts the block of a function that returns a future of a `Result`.
    fn returned_task(&self, block: &mut BlockExpr) {
        let Some(tail) = &mut block.as_mut().tail_expr else { return };
        let t = self.t;
        if let Some(info) = t.eir_sem.type_of_expr_opt(tail)
            && let Some(result) = info.original.clone().future_output(t.db)
        {
            let b = self.builder(tail);
            let inner = super::take_eir(tail);
            *tail = b.result_conv(ResultConv::UnwrapTask, result, inner, info.original);
        }
    }

    // --- `throw` and `?`

    /// Leaves the body with the error of the type `from`, converted by `From::from` if needed.
    /// `None` if the body does not return a `Result`.
    fn fail(&mut self, b: &SyntheticBuilder<'_, 'db>, mut error: Expr, from: &hir::Type<'db>) -> Option<Expr> {
        let t = self.t;
        let (to, result) = match self.bodies.last()? {
            Body::Throws { error } => (error.clone(), None),
            Body::Value { error, result, .. } => (error.clone(), Some(result.clone())),
            Body::Other => return None,
        };
        // the return type may have unnormalized projections such as `Self::Err`: compared in C#
        if !t.is_same_cs_type(from, &to) {
            let function = t.lang_items.From()?.function(t.db, sym::from)?;
            let function = b.path_expr(
                hir::PathResolution::Def(hir::ModuleDef::Function(function)),
                Some(vec![to.clone(), from.clone()]),
                None,
            );
            error = b.call(function, vec![error], to.clone());
        }
        Some(match result {
            None => throw(b, error, to),
            Some(result) => b.return_expr(Some(self.err_value(b, error, &result))),
        })
    }

    fn body_error(&self) -> Option<hir::Type<'db>> {
        match self.bodies.last()? {
            Body::Throws { error } | Body::Value { error, .. } => Some(error.clone()),
            Body::Other => None,
        }
    }

    /// Notes that the error of the body is thrown in it.
    fn thrown(&mut self) {
        if let Some(Body::Value { throws, .. }) = self.bodies.last_mut() {
            *throws = true;
        }
    }

    fn convert_try(&mut self, expr: &mut Expr) {
        let t = self.t;
        let Expr::TryExpr(try_expr) = &*expr else { unreachable!() };
        let Some(info) = t.eir_sem.type_of_expr_opt(try_expr.expr()) else { return };
        let Some((ok, error)) = t.result_args(&info.original) else { return };
        let Some(body_error) = self.body_error() else { return };
        let b = self.builder(expr);

        if let Some(call) = t.throwing_call(try_expr.expr()) {
            replace_node!(expr as Expr::TryExpr(try_expr) = try_expr.into_inner().expr);
            if t.is_same_cs_type(&error, &body_error) {
                self.thrown();
                let inner = super::take_eir(expr);
                *expr = self.call_value(inner, &call);
            } else {
                let inner = super::take_eir(expr);
                let (pat, binding) = b.binding_pat("err", error.clone());
                let handler = self.fail(&b, b.binding_expr(binding), &error).unwrap();
                *expr = self.try_call(inner, &call, pat, handler, call.ok.clone());
            }
            return;
        }
        // `f().map_err(g)?`
        if let Some(receiver) = self.receiver_of(try_expr.expr(), "map_err")
            && let Some(call) = t.throwing_call(receiver)
        {
            replace_node!(expr as Expr::TryExpr(try_expr) = try_expr.into_inner().expr);
            let (receiver, function) = self.take_receiver_and_argument(expr);
            let (pat, mapped) = self.applied(&b, function, &call.error, &error);
            let handler = self.fail(&b, mapped, &error).unwrap();
            *expr = self.try_call(receiver, &call, pat, handler, ok);
            return;
        }
        // a value: `TryToMatch` returns its error from a body of a `Result` value
        if let Some(Body::Throws { .. }) = self.bodies.last() {
            if t.is_same_cs_type(&error, &body_error) {
                replace_node!(expr as Expr::TryExpr(try_expr) = try_expr.into_inner().expr);
                let inner = super::take_eir(expr);
                *expr = b.result_conv(ResultConv::Unwrap, info.original, inner, ok);
            } else {
                let (pat, binding) = b.binding_pat("err", error.clone());
                let failed = self.fail(&b, b.binding_expr(binding), &error).unwrap();
                let (val_pat, val) = b.binding_pat("val", ok.clone());
                let lang = t.lang_items;
                let arms = vec![
                    b.match_arm(
                        b.tuple_struct_pat(variant_def(lang.ResultOk().unwrap()), vec![val_pat], info.original.clone()),
                        b.binding_expr(val),
                    ),
                    b.match_arm(
                        b.tuple_struct_pat(variant_def(lang.ResultErr().unwrap()), vec![pat], info.original.clone()),
                        failed,
                    ),
                ];
                replace_node!(expr as Expr::TryExpr(try_expr) = try_expr.into_inner().expr);
                let inner = super::take_eir(expr);
                *expr = b.match_expr(inner, arms, ok);
            }
        }
    }

    /// The function applied to an error: the pattern of the error and the value. A closure of a
    /// plain body is its body.
    fn applied(
        &self,
        b: &SyntheticBuilder<'_, 'db>,
        function: Expr,
        from: &hir::Type<'db>,
        to: &hir::Type<'db>,
    ) -> (Pat, Expr) {
        if let Expr::ClosureExpr(closure) = &function
            && is_applicable(&function)
        {
            return (closure.param_list().params().next().unwrap().pat().clone(), closure.body().clone());
        }
        let (pat, binding) = b.binding_pat("err", from.clone());
        (pat, b.call(function, vec![b.binding_expr(binding)], to.clone()))
    }

    // --- the returned values

    fn returned_block(&mut self, block: &mut BlockExpr) {
        if let Some(tail) = &mut block.as_mut().tail_expr {
            self.returned(tail);
        }
    }

    /// Converts an expression whose value is returned from a function that throws.
    fn returned(&mut self, expr: &mut Expr) {
        let t = self.t;
        let Some(result) = t.eir_sem.type_of_expr_opt(expr).map(|info| info.original) else {
            // (the block of an expanded macro)
            if let Expr::MacroStmts(stmts) = expr
                && let Some(tail) = &mut stmts.as_mut().tail_expr
            {
                self.returned(tail);
            }
            return;
        };
        let Some((ok, error)) = t.result_args(&result) else { return };
        let b = self.builder(expr);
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
                    node.node_info = b.info(ok.clone());
                    self.returned_block(&mut node.then_branch);
                    match &mut node.else_branch {
                        Some(ElseBranch::IfExpr(inner)) => if_expr = inner,
                        Some(ElseBranch::Block(block)) => return self.returned_block(block),
                        None => return,
                    }
                }
            }
            Expr::MatchExpr(match_expr) => {
                let node = match_expr.as_mut();
                node.node_info = b.info(ok);
                for arm in node.match_arm_list.as_mut().arms.iter_mut() {
                    self.returned(&mut arm.as_mut().expr);
                }
                return;
            }
            Expr::ReturnExpr(_) => return,
            // (the `return`s are converted when they are visited)
            Expr::LoopExpr(loop_expr) => return super::implicit_returns::loop_breaks_to_returns(loop_expr),
            _ if t.eir_sem.is_divergent(expr) => return,
            _ => {}
        }
        if let Some(call) = t.throwing_call(expr) {
            let inner = super::take_eir(expr);
            *expr = self.call_value(inner, &call);
            return;
        }
        if let Some(receiver) = self.receiver_of(expr, "map_err")
            && let Some(call) = t.throwing_call(receiver)
        {
            let (receiver, function) = self.take_receiver_and_argument(expr);
            let (pat, mapped) = self.applied(&b, function, &call.error, &error);
            let handler = throw(&b, mapped, error);
            *expr = self.try_call(receiver, &call, pat, handler, ok);
            return;
        }
        if let Expr::CallExpr(call) = expr
            && let Expr::PathExpr(path) = call.expr()
            && let Some(resolution) = t.eir_sem.resolve_path(path.path())
        {
            let is_ok = Some(resolution.clone()) == t.lang_items.ResultOk().map(variant_def);
            let is_err = Some(resolution) == t.lang_items.ResultErr().map(variant_def);
            if is_ok || is_err {
                replace_node!(
                    expr as Expr::CallExpr(call) = {
                        let value = call.into_inner().arg_list.into_inner().args.into_iter().next().unwrap();
                        if is_ok { value } else { throw(&b, value, error) }
                    }
                );
                return;
            }
        }
        let inner = super::take_eir(expr);
        *expr = b.result_conv(ResultConv::Unwrap, result, inner, ok);
    }

    // --- the calls

    /// The call with the type of its value.
    fn call_value(&self, expr: Expr, call: &ThrowingCall<'db>) -> Expr {
        let b = self.builder(&expr);
        if let Some(mapped) = self.t.mapped_call(&expr) {
            let is_task = matches!(mapped, MappedCall::Task(_));
            let mut expr = match expr {
                Expr::AwaitExpr(e) => e.into_inner().expr,
                expr => expr,
            };
            let (mut inner, function) = self.take_receiver_and_argument(&mut expr);
            if is_task {
                let task = self.t.eir_sem.type_of_expr(&inner).original;
                inner = b.await_expr(inner, task.future_output(self.t.db).unwrap());
            }
            let inner_call = self.t.throwing_call(&inner).expect("the call of a mapped call");
            let value = self.call_value(inner, &inner_call);
            return self.apply(&b, function, value, &inner_call.ok, &call.ok);
        }
        let mut value = match expr {
            Expr::AwaitExpr(e) => b.await_expr(e.into_inner().expr, call.ok.clone()),
            Expr::CallExpr(e) => {
                let e = e.into_inner();
                b.call(e.expr, e.arg_list.into_inner().args.into_vec(), call.ok.clone())
            }
            _ => unreachable!("a throwing call"),
        };
        match &mut value {
            Expr::AwaitExpr(e) => e.as_mut().node_info = b.throwing_info(call.ok.clone()),
            Expr::CallExpr(e) => e.as_mut().node_info = b.throwing_info(call.ok.clone()),
            _ => unreachable!(),
        }
        value
    }

    /// `function(value)`: `{ let p = value; body }` for a closure.
    fn apply(
        &self,
        b: &SyntheticBuilder<'_, 'db>,
        function: Expr,
        value: Expr,
        from: &hir::Type<'db>,
        to: &hir::Type<'db>,
    ) -> Expr {
        let (mut statements, value) = split_block(value);
        // the call of a function returning `()` is a statement (`void`)
        let value = if from.is_unit() {
            statements.push(b.expr_stmt(value));
            b.unit_expr(from.clone())
        } else {
            value
        };
        let result = match function {
            Expr::ClosureExpr(closure) => {
                let closure = closure.into_inner();
                let pat = closure.param_list.params().next().unwrap().pat().clone();
                match &pat {
                    Pat::WildcardPat(_) if from.is_unit() => {}
                    Pat::WildcardPat(_) => statements.push(b.expr_stmt(value)),
                    _ => statements.push(b.let_stmt(pat, value)),
                }
                closure.body
            }
            function => b.call(function, vec![value], to.clone()),
        };
        if statements.is_empty() { result } else { b.typed_block_expr(statements, result, to.clone()) }
    }

    /// `try { f() } catch (pat) { handler }` of a throwing call.
    fn try_call(&self, expr: Expr, call: &ThrowingCall<'db>, pat: Pat, handler: Expr, ty: hir::Type<'db>) -> Expr {
        self.try_call_mapped(expr, call, |value| value, pat, handler, ty)
    }

    /// `try { map(f()) } catch (pat) { handler }`. The arguments that may throw are evaluated
    /// before the `try`, and `map` does not throw.
    fn try_call_mapped(
        &self,
        mut expr: Expr,
        call: &ThrowingCall<'db>,
        map: impl FnOnce(Expr) -> Expr,
        pat: Pat,
        handler: Expr,
        ty: hir::Type<'db>,
    ) -> Expr {
        let b = self.builder(&expr);
        let mut before = Vec::new();
        {
            let mut inner = &mut expr;
            loop {
                let is_mapped = self.t.mapped_call(inner).is_some();
                if let Expr::AwaitExpr(e) = inner {
                    inner = &mut e.as_mut().expr;
                }
                if !is_mapped {
                    break;
                }
                let Expr::CallExpr(call) = inner else { unreachable!("a mapped call") };
                inner = &mut call.as_mut().arg_list.as_mut().args.as_mut()[0];
            }
            let Expr::CallExpr(inner) = inner else { unreachable!("a throwing call") };
            let args = &mut inner.as_mut().arg_list.as_mut().args;
            if let Some(last) = args.iterator().collect::<Vec<_>>().iter().rposition(|arg| self.may_throw(arg)) {
                for arg in args.as_mut()[..=last].iter_mut() {
                    self.evaluate_before(arg, &mut before);
                }
            }
        }
        let (mut statements, value) = split_block(self.call_value(expr, call));
        // the call of a function returning `()` is a statement (`void`)
        let try_block = if call.ok.is_unit() {
            let mapped = map(b.unit_expr(call.ok.clone()));
            let tail = (!matches!(mapped, Expr::TupleExpr(_))).then_some(mapped);
            match tail {
                Some(tail) => {
                    statements.push(b.expr_stmt(value));
                    b.block(statements, Some(tail))
                }
                None => b.block(statements, Some(value)),
            }
        } else {
            b.block(statements, Some(map(value)))
        };
        let handler = match handler {
            Expr::BlockExpr(block) if block.modifier().is_none() => block,
            handler => b.block(vec![], Some(handler)),
        };
        // an error that has no value
        if matches!(self.t.cs_error(&call.error), CsError::Never) {
            let mut block = try_block;
            before.extend(super::take_eir(&mut block.as_mut().statements).into_vec());
            let tail = block.as_mut().tail_expr.take().unwrap();
            return if before.is_empty() { tail } else { b.typed_block_expr(before, tail, ty) };
        }
        let result = b.try_catch(try_block, call.error.clone(), pat, handler, ty.clone());
        if before.is_empty() { result } else { b.typed_block_expr(before, result, ty) }
    }

    /// `try { Ok(f()) } catch (e) { Err(e) }`.
    fn result_value(&self, expr: Expr, call: &ThrowingCall<'db>) -> Expr {
        let b = self.builder(&expr);
        let info = self.t.eir_sem.type_of_expr(&expr);
        let ok = self.t.lang_items.ResultOk().unwrap();
        let (pat, binding) = b.binding_pat("err", call.error.clone());
        let handler = self.err_value(&b, b.binding_expr(binding), &call.result);
        let _ = info;
        self.try_call_mapped(
            expr,
            call,
            |value| b.call(b.path_expr(variant_def(ok), None, None), vec![value], call.result.clone()),
            pat,
            handler,
            call.result.clone(),
        )
    }

    /// `try { f(); } catch { }`.
    fn ignore_error(&self, expr: Expr, call: &ThrowingCall<'db>) -> Expr {
        let b = self.builder(&expr);
        let unit = hir::Type::new_tuple(self.t.db, &[]);
        let empty = b.block_expr(vec![], None);
        let mut result = self.try_call(expr, call, self.wildcard(), empty, unit);
        // the value is not used
        if let Expr::TryCatchExpr(try_catch) = &mut result {
            let block = try_catch.as_mut().try_block.as_mut();
            if let Some(tail) = block.tail_expr.take() {
                let mut statements = super::take_eir(&mut block.statements).into_vec();
                statements.push(b.expr_stmt(tail));
                block.statements = statements.into();
            }
        }
        result
    }

    /// Whether evaluating the expression may throw the error of a `Result` that a `try` around it
    /// would catch.
    fn may_throw(&self, expr: &Expr) -> bool {
        contains(expr, &mut |e| {
            matches!(e, Expr::TryExpr(_) | Expr::ReturnExpr(_)) || self.t.throwing_callee(e).is_some()
        })
    }

    /// Moves the argument to a `let` before, unless it is a place or a constant.
    fn evaluate_before(&self, arg: &mut Expr, before: &mut Vec<Stmt>) {
        fn is_simple(expr: &Expr) -> bool {
            match expr {
                Expr::PathExpr(_) | Expr::Literal(_) | Expr::ClosureExpr(_) => true,
                Expr::FieldExpr(e) => is_simple(e.expr()),
                Expr::RefExpr(e) => is_simple(e.expr()),
                _ => false,
            }
        }
        if is_simple(arg) {
            return;
        }
        let Some(info) = self.t.eir_sem.type_of_expr_opt(arg) else { return };
        let b = self.builder(arg);
        let (pat, binding) = b.binding_pat("tmp", info.original.clone());
        let value = std::mem::replace(arg, b.binding_expr_replacing(binding, info));
        before.push(b.early_let_stmt(pat, value));
    }

    // --- `match` and `if let`

    /// `if let pat = f() { a } else { b }` as `match f() { pat => a, _ => b }`.
    fn if_let_to_match(&self, if_expr: &mut IfExpr) -> Option<Expr> {
        let t = self.t;
        let first = first_let(if_expr.condition())?;
        let (scrutinee, variant) = self.scrutinee_of(first);
        let call = t.throwing_call(scrutinee)?;
        // the condition after the first `let` would leave to the `else`
        let is_chain = !matches!(if_expr.condition(), Expr::LetExpr(_));
        if is_chain && if_expr.else_branch().is_some() {
            return None;
        }
        let ty = (t.eir_sem.type_of_expr_opt(&Expr::IfExpr(if_expr.clone())))
            .map(|info| info.original)
            .unwrap_or_else(|| hir::Type::new_tuple(t.db, &[]));
        let node = if_expr.clone().into_inner();
        let (condition, rest) = split_first_let(node.condition);
        let mut condition = condition.into_inner();
        let b = self.builder(&condition.expr);
        if let Some(variant) = variant {
            let Pat::TupleStructPat(pat) = condition.pat else { unreachable!() };
            let field = pat.fields().next().unwrap().clone();
            condition.pat = b.tuple_struct_pat(variant_def(variant), vec![field], call.result.clone());
            condition.expr = self.take_receiver(&mut condition.expr);
        }
        let then_branch = match rest {
            Some(rest) => b.if_expr(rest, node.then_branch, ty.clone()),
            None => Expr::BlockExpr(node.then_branch),
        };
        let other = match node.else_branch {
            Some(ElseBranch::Block(block)) => Expr::BlockExpr(block),
            Some(ElseBranch::IfExpr(inner)) => Expr::IfExpr(inner),
            None => b.block_expr(vec![], None),
        };
        Some(b.match_expr(
            condition.expr,
            vec![
                b.match_arm(condition.pat, then_branch),
                b.match_arm(self.wildcard(), other),
            ],
            ty,
        ))
    }

    /// The scrutinee of the `let`. For `Some(p) = f().err()` (or `ok`), it is `f()`, with the variant
    /// of `Result` whose field is `p`.
    fn scrutinee_of<'e>(&self, let_expr: &'e LetExpr) -> (&'e Expr, Option<hir::EnumVariant>) {
        let lang = self.t.lang_items;
        let is_some = matches!(let_expr.pat(), Pat::TupleStructPat(pat)
            if self.t.eir_sem.resolve_pattern_path(pat.path()) == lang.OptionSome().map(variant_def)
                && pat.fields().next().is_some_and(|field| !matches!(field, Pat::RestPat(_))));
        if is_some {
            for (method, variant) in [("err", lang.ResultErr()), ("ok", lang.ResultOk())] {
                if let Some(receiver) = self.receiver_of(let_expr.expr(), method) {
                    return (receiver, variant);
                }
            }
        }
        (let_expr.expr(), None)
    }

    /// The field of a pattern `Ok(field)` (`true`) or `Err(field)`.
    fn variant_field(&self, pat: &Pat) -> Option<(bool, Pat)> {
        let Pat::TupleStructPat(pat) = pat else { return None };
        let resolved = self.t.eir_sem.resolve_pattern_path(pat.path())?;
        let lang = self.t.lang_items;
        let is_ok = Some(&resolved) == lang.ResultOk().map(variant_def).as_ref();
        let is_err = Some(&resolved) == lang.ResultErr().map(variant_def).as_ref();
        if !is_ok && !is_err {
            return None;
        }
        let field = pat.fields().next()?;
        // (`Ok(..)`)
        let field = if matches!(field, Pat::RestPat(_)) { self.wildcard() } else { field.clone() };
        Some((is_ok, field))
    }

    fn is_irrefutable(&self, pat: &Pat) -> bool {
        match pat {
            Pat::WildcardPat(_) => true,
            Pat::IdentPat(ident) => {
                ident.pat().is_none() && self.t.eir_sem.resolve_bind_pat_to_const(ident).is_none()
            }
            Pat::TuplePat(tuple) => tuple.fields().all(|field| self.is_irrefutable(field)),
            _ => false,
        }
    }

    fn is_plain(&self, pat: &Pat) -> bool {
        !matches!(pat, Pat::TuplePat(_)) && self.is_irrefutable(pat)
    }

    /// The match of a throwing call (see the type), or `None` to match the `Result` value.
    fn convert_match(&mut self, expr: &Expr, call: &ThrowingCall<'db>) -> Option<Expr> {
        let t = self.t;
        let Expr::MatchExpr(match_expr) = expr else { return None };
        let ty = t.eir_sem.type_of_expr_opt(expr)?.original;
        let b = self.builder(expr);
        let scrutinee = match_expr.expr().clone();
        let mut is_copied = false;

        // the arms by the variant
        let mut oks: Vec<Arm> = Vec::new();
        let mut errs: Vec<Arm> = Vec::new();
        for arm in match_expr.match_arm_list().arms() {
            let guard = arm.guard().cloned();
            let value = arm.expr().clone();
            if let Some((is_ok, pat)) = self.variant_field(arm.pat()) {
                let arms = if is_ok { &mut oks } else { &mut errs };
                arms.push(Arm { pat, guard, expr: value });
            } else if matches!(arm.pat(), Pat::WildcardPat(_)) && guard.is_none() {
                let is_complete =
                    |arms: &[Arm]| arms.iter().any(|arm| arm.guard.is_none() && self.is_irrefutable(&arm.pat));
                is_copied = !is_complete(&oks) && !is_complete(&errs) && contains(&value, &mut |e| matches!(e, Expr::CallExpr(_)));
                for arms in [&mut oks, &mut errs] {
                    if !is_complete(arms) {
                        arms.push(Arm { pat: self.wildcard(), guard: None, expr: value.clone() });
                    }
                }
            } else {
                return None;
            }
        }
        if oks.is_empty() || errs.is_empty() {
            return None;
        }

        // the errors
        let is_single = |arms: &[Arm]| arms.len() == 1 && arms[0].guard.is_none();
        let mut leaves = errs.iter().all(|arm| self.leaves(&arm.expr));
        let rethrows = is_single(&errs)
            && self.body_error().is_some_and(|error| t.is_same_cs_type(&error, &call.error))
            && self.is_rethrow(&errs[0]);
        let (err_pat, mut handler) = if is_single(&errs) && self.is_plain(&errs[0].pat) {
            let arm = errs.pop().unwrap();
            (arm.pat, arm.expr)
        } else {
            let (pat, binding) = b.binding_pat("err", call.error.clone());
            let arms = errs.into_iter().map(|arm| self.arm(&b, arm)).collect();
            (pat, b.match_expr(b.binding_expr(binding), arms, ty.clone()))
        };

        // the value
        let is_value = is_single(&oks)
            && match (&oks[0].pat, &oks[0].expr) {
                (Pat::IdentPat(pat), Expr::PathExpr(path)) => {
                    let binding = t.eir_sem.binding_of(pat);
                    binding.is_some() && binding == t.eir_sem.resolve_path_binding(path.path())
                }
                _ => false,
            };
        let mut value_of = |this: &mut Self, scrutinee: Expr| {
            if rethrows {
                this.thrown();
                this.call_value(scrutinee, call)
            } else {
                this.try_call(scrutinee, call, err_pat.clone(), handler.clone(), call.ok.clone())
            }
        };
        if is_value {
            return Some(value_of(self, scrutinee));
        }
        // the errors leave a block with their value
        let mut label = None;
        let is_simple = is_single(&oks) && self.is_irrefutable(&oks[0].pat);
        if !leaves
            && !(is_simple && self.does_not_throw(&oks[0].expr))
            && !is_copied
            && (is_simple || !call.ok.is_unit())
        {
            let name = syntax::ast::make::lifetime(&format!("'r2cs_match_{}", self.labels));
            self.labels += 1;
            handler = self.break_with(&b, handler, &name, &ty);
            label = Some(name);
            leaves = true;
        }
        let block = |statements: Vec<Stmt>, tail: Expr| match &label {
            Some(label) => b.labeled_block_expr(label, statements, tail, ty.clone()),
            None if statements.is_empty() => tail,
            None => b.typed_block_expr(statements, tail, ty.clone()),
        };
        let value_of = |this: &mut Self, scrutinee: Expr| {
            if rethrows {
                this.thrown();
                this.call_value(scrutinee, call)
            } else {
                this.try_call(scrutinee, call, err_pat.clone(), handler.clone(), call.ok.clone())
            }
        };
        if leaves {
            let value = value_of(self, scrutinee);
            if is_single(&oks) && (self.is_irrefutable(&oks[0].pat) || call.ok.is_unit()) {
                let arm = oks.pop().unwrap();
                let first = match &arm.pat {
                    // the binding of a `()`
                    Pat::IdentPat(_) if call.ok.is_unit() => vec![
                        b.expr_stmt(value),
                        b.let_stmt(arm.pat.clone(), b.unit_expr(call.ok.clone())),
                    ],
                    _ if call.ok.is_unit() => vec![b.expr_stmt(value)],
                    _ => vec![b.let_stmt(arm.pat.clone(), value)],
                };
                return Some(block(first, arm.expr));
            }
            if call.ok.is_unit() {
                return None;
            }
            let arms = oks.into_iter().map(|arm| self.arm(&b, arm)).collect();
            return Some(block(vec![], b.match_expr(value, arms, ty.clone())));
        }
        // a value made from the binding without a call, which does not throw
        if is_single(&oks) && self.is_irrefutable(&oks[0].pat) && self.does_not_throw(&oks[0].expr) {
            let arm = oks.pop().unwrap();
            let mut result = self.try_call(scrutinee, call, err_pat, handler, ty);
            let mut target = &mut result;
            if let Expr::BlockExpr(block) = target {
                target = block.as_mut().tail_expr.as_mut()?;
            }
            let Expr::TryCatchExpr(try_catch) = target else { return None };
            let block = try_catch.as_mut().try_block.as_mut();
            let value = block.tail_expr.take()?;
            let mut statements = super::take_eir(&mut block.statements).into_vec();
            match &arm.pat {
                Pat::WildcardPat(_) => statements.push(b.expr_stmt(value)),
                _ if call.ok.is_unit() => {
                    statements.push(b.expr_stmt(value));
                    if let Pat::IdentPat(_) = &arm.pat {
                        statements.push(b.let_stmt(arm.pat.clone(), b.unit_expr(call.ok.clone())));
                    }
                }
                _ => statements.push(b.let_stmt(arm.pat, value)),
            }
            block.statements = statements.into();
            // (`{}`)
            block.tail_expr = Some(arm.expr);
            return Some(result);
        }
        None
    }

    /// The expression whose value leaves the block of the label. The `break`s are at the ends of the
    /// branches.
    fn break_with(&self, b: &SyntheticBuilder<'_, 'db>, mut expr: Expr, label: &Lifetime, ty: &hir::Type<'db>) -> Expr {
        match &mut expr {
            expr if self.leaves(expr) => {}
            Expr::BlockExpr(block) if block.modifier().is_none() => self.break_block_with(b, block, label, ty),
            Expr::IfExpr(first) => {
                let mut if_expr = first;
                loop {
                    let node = if_expr.as_mut();
                    self.break_block_with(b, &mut node.then_branch, label, ty);
                    let empty = || ElseBranch::Block(b.block(vec![], None));
                    match node.else_branch.get_or_insert_with(empty) {
                        ElseBranch::IfExpr(inner) => if_expr = inner,
                        ElseBranch::Block(block) => break self.break_block_with(b, block, label, ty),
                    }
                }
            }
            Expr::MatchExpr(match_expr) => {
                for arm in match_expr.as_mut().match_arm_list.as_mut().arms.iter_mut() {
                    let arm = arm.as_mut();
                    let value = super::take_eir(&mut arm.expr);
                    arm.expr = self.break_with(b, value, label, ty);
                }
            }
            // `{ value; break 'l }`
            _ if ty.is_unit() => {
                return b.block_expr(vec![b.expr_stmt(expr)], Some(b.labeled_break_expr(label, None)));
            }
            _ => return b.labeled_break_expr(label, Some(expr)),
        }
        expr
    }

    fn break_block_with(&self, b: &SyntheticBuilder<'_, 'db>, block: &mut BlockExpr, label: &Lifetime, ty: &hir::Type<'db>) {
        if self.block_leaves(block) {
            return;
        }
        let tail = &mut block.as_mut().tail_expr;
        *tail = Some(match tail.take() {
            Some(tail) => self.break_with(b, tail, label, ty),
            None => b.labeled_break_expr(label, None),
        });
    }

    fn arm(&self, b: &SyntheticBuilder<'_, 'db>, arm: Arm) -> MatchArm {
        let mut result = b.match_arm(arm.pat, arm.expr);
        result.as_mut().guard = arm.guard;
        result
    }

    /// Whether the arm of the error only leaves the body with it: `Err(e) => return Err(e)`, or its
    /// conversion by [`Self::returned`].
    fn is_rethrow(&self, arm: &Arm) -> bool {
        let t = self.t;
        let Pat::IdentPat(pat) = &arm.pat else { return false };
        let binding = t.eir_sem.binding_of(pat);
        let is_error = |expr: &Expr| {
            // `From::from(e)` of the same type
            let expr = match expr {
                Expr::CallExpr(call)
                    if let Expr::PathExpr(path) = call.expr()
                        && let Some(hir::PathResolution::Def(hir::ModuleDef::Function(f))) =
                            t.eir_sem.resolve_path(path.path())
                        && f.name(t.db).as_str() == "from"
                        && matches!(hir::HasContainer::container(&f, t.db), hir::ItemContainer::Trait(from) if Some(from) == t.lang_items.From()) =>
                {
                    call.arg_list().args().next().unwrap()
                }
                expr => expr,
            };
            matches!(expr, Expr::PathExpr(path)
                if binding.is_some() && binding == t.eir_sem.resolve_path_binding(path.path()))
        };
        fn single(expr: &Expr) -> &Expr {
            match expr {
                Expr::BlockExpr(block) if block.modifier().is_none() => {
                    match (&block.statements().collect::<Vec<_>>()[..], block.tail_expr()) {
                        ([], Some(tail)) => single(tail),
                        ([Stmt::ExprStmt(stmt)], None) => single(stmt.expr()),
                        _ => expr,
                    }
                }
                _ => expr,
            }
        }
        match single(&arm.expr) {
            Expr::PanicExpr(panic) => panic.kind() == PanicKind::Thrown && is_error(panic.message()),
            Expr::ReturnExpr(returned) => returned.expr().is_some_and(|value| match value {
                Expr::CallExpr(call) => {
                    matches!(call.expr(), Expr::PathExpr(path)
                        if t.eir_sem.resolve_path(path.path()) == t.lang_items.ResultErr().map(variant_def))
                        && call.arg_list().args().next().is_some_and(is_error)
                }
                _ => false,
            }),
            _ => false,
        }
    }

    /// Whether the expression does not give a value.
    fn leaves(&self, expr: &Expr) -> bool {
        match expr {
            Expr::ReturnExpr(_) | Expr::BreakExpr(_) | Expr::ContinueExpr(_) | Expr::PanicExpr(_) => true,
            Expr::BlockExpr(block) if block.modifier().is_none() => self.block_leaves(block),
            Expr::IfExpr(if_expr) => {
                self.block_leaves(if_expr.then_branch())
                    && match if_expr.else_branch() {
                        Some(ElseBranch::Block(block)) => self.block_leaves(block),
                        Some(ElseBranch::IfExpr(inner)) => self.leaves(&Expr::IfExpr(inner.clone())),
                        None => false,
                    }
            }
            Expr::MatchExpr(match_expr) => {
                match_expr.match_arm_list().arms().all(|arm| self.leaves(arm.expr()))
            }
            _ => self.t.eir_sem.is_divergent(expr),
        }
    }

    fn block_leaves(&self, block: &BlockExpr) -> bool {
        block.tail_expr().is_some_and(|tail| self.leaves(tail))
            || block.statements().any(|stmt| matches!(stmt, Stmt::ExprStmt(stmt) if self.leaves(stmt.expr())))
    }

    /// Whether evaluating the expression has no call but of a constructor of an enum or a struct.
    fn does_not_throw(&self, expr: &Expr) -> bool {
        let t = self.t;
        !contains(expr, &mut |e| match e {
            Expr::CallExpr(call) => !matches!(call.expr(), Expr::PathExpr(path) if matches!(
                t.eir_sem.resolve_path(path.path()),
                Some(hir::PathResolution::Def(hir::ModuleDef::EnumVariant(_) | hir::ModuleDef::Adt(_)))
            )),
            Expr::PathExpr(_)
            | Expr::Literal(_)
            | Expr::FieldExpr(_)
            | Expr::RefExpr(_)
            | Expr::TupleExpr(_)
            | Expr::RecordExpr(_) => false,
            Expr::BlockExpr(block) => block.modifier().is_some() || block.statements().next().is_some(),
            _ => true,
        })
    }

    // --- the methods of `Result`

    /// The receiver, if the expression is a call of the method of `Result`.
    fn receiver_of<'e>(&self, expr: &'e Expr, method: &str) -> Option<&'e Expr> {
        let t = self.t;
        let Expr::CallExpr(call) = expr else { return None };
        let Expr::PathExpr(path) = call.expr() else { return None };
        let Some(hir::PathResolution::Def(hir::ModuleDef::Function(f))) = t.eir_sem.resolve_path(path.path()) else {
            return None;
        };
        if f.name(t.db).as_str() != method {
            return None;
        }
        let hir::ItemContainer::Impl(impl_) = hir::HasContainer::container(&f, t.db) else { return None };
        if impl_.trait_(t.db).is_some() || t.ok_type(&impl_.self_ty(t.db)).is_none() {
            return None;
        }
        call.arg_list().args().next()
    }

    /// `str::parse` or `FromStr::from_str` of `u8`, `u16`, `u32` or `u64`.
    fn is_unsigned_parse(&self, expr: &Expr, call: &ThrowingCall<'db>) -> bool {
        let Expr::CallExpr(call_expr) = expr else { return false };
        let Expr::PathExpr(path) = call_expr.expr() else { return false };
        let Some(hir::PathResolution::Def(hir::ModuleDef::Function(f))) = self.t.eir_sem.resolve_path(path.path()) else {
            return false;
        };
        let db = self.t.db;
        matches!(f.name(db).as_str(), "parse" | "from_str")
            && (call.error.as_adt()).is_some_and(|error| error.name(db).as_str() == "ParseIntError")
            && self.t.unsigned_parse_name(&call.ok).is_some()
    }

    fn take_receiver(&self, expr: &mut Expr) -> Expr {
        let Expr::CallExpr(call) = super::take_eir(expr) else { unreachable!() };
        call.into_inner().arg_list.into_inner().args.into_iter().next().unwrap()
    }

    fn take_receiver_and_argument(&self, expr: &mut Expr) -> (Expr, Expr) {
        let Expr::CallExpr(call) = super::take_eir(expr) else { unreachable!() };
        let mut args = call.into_inner().arg_list.into_inner().args.into_iter();
        (args.next().unwrap(), args.next().unwrap())
    }
}

/// The statements and the value of a block that only groups them.
fn split_block(expr: Expr) -> (Vec<Stmt>, Expr) {
    match expr {
        Expr::BlockExpr(block) if block.modifier().is_none() && block.tail_expr().is_some() => {
            let block = block.into_inner();
            (block.statements.into_vec(), block.tail_expr.unwrap())
        }
        expr => (vec![], expr),
    }
}

/// Makes the value of `try { f() } catch ..` the `value` instead of that of the call.
fn with_value(b: &SyntheticBuilder<'_, '_>, expr: &mut Expr, value: Expr) {
    match expr {
        Expr::BlockExpr(block) => with_value(b, block.as_mut().tail_expr.as_mut().unwrap(), value),
        Expr::TryCatchExpr(try_catch) => {
            let block = try_catch.as_mut().try_block.as_mut();
            let mut statements = super::take_eir(&mut block.statements).into_vec();
            statements.extend(block.tail_expr.take().map(|call| b.expr_stmt(call)));
            block.statements = statements.into();
            block.tail_expr = Some(value);
        }
        // the call that has no error
        call => {
            let inner = super::take_eir(call);
            *call = b.block_expr(vec![b.expr_stmt(inner)], Some(value));
        }
    }
}

/// The first condition of a `&&` chain, if it is a `let`.
fn first_let(condition: &Expr) -> Option<&LetExpr> {
    match condition {
        Expr::LetExpr(let_expr) => Some(let_expr),
        Expr::BinExpr(e) if e.op_kind() == BinaryOp::LogicOp(LogicOp::And) => first_let(e.lhs()),
        _ => None,
    }
}

/// The [`first_let`], and the condition of the rest.
fn split_first_let(condition: Expr) -> (LetExpr, Option<Expr>) {
    match condition {
        Expr::LetExpr(let_expr) => (let_expr, None),
        Expr::BinExpr(mut e) => {
            let (first, rest) = split_first_let(super::take_eir(&mut e.as_mut().lhs));
            let rest = match rest {
                Some(rest) => {
                    e.as_mut().lhs = rest;
                    Expr::BinExpr(e)
                }
                None => e.into_inner().rhs,
            };
            (first, Some(rest))
        }
        _ => unreachable!("a chain that starts with a `let`"),
    }
}

fn variant_def<'db>(variant: hir::EnumVariant) -> hir::PathResolution<'db> {
    hir::PathResolution::Def(hir::ModuleDef::EnumVariant(variant))
}

/// Whether the expression, or an expression in it that is evaluated with it (not in a closure or an
/// async block), matches.
fn contains(expr: &Expr, matches: &mut dyn FnMut(&Expr) -> bool) -> bool {
    struct Finder<'a> {
        matches: &'a mut dyn FnMut(&Expr) -> bool,
    }

    impl MutatingEirVisitor for Finder<'_> {
        type Break = ();

        fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
            if (self.matches)(expr) {
                return ControlFlow::Break(());
            }
            match expr {
                Expr::ClosureExpr(_) => ControlFlow::Continue(()),
                Expr::BlockExpr(block) if matches!(block.modifier(), Some(BlockModifier::Async)) => {
                    ControlFlow::Continue(())
                }
                _ => expr.accept_children_mut(self),
            }
        }
    }

    expr.clone().accept_mut(&mut Finder { matches }).is_break()
}

