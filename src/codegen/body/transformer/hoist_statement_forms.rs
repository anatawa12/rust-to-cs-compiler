use crate::codegen::body::eir::*;
use crate::codegen::body::transformer::needs_statement_form;
use crate::codegen::body::{Binding, EirSemantics};
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer hoists a block-like expression that needs the statement form (see
    /// [`needs_statement_form`]), such as `match e { Ok(v) => v, Err(e) => return .. }` made from
    /// `?`, out of an expression to a `let` just before the statement:
    ///
    /// ```text
    /// return Ok(S { a: x.get("a")?, b: x.get("b")? });
    /// // →
    /// let tmp = match x.get("a") { .. };
    /// let tmp = match x.get("b") { .. };
    /// return Ok(S { a: tmp, b: tmp });
    /// ```
    ///
    /// `ExpandBlockExpr` then makes the `let`s statements.
    ///
    /// To keep the evaluation order, the expressions evaluated before it in the statement are
    /// hoisted too, unless they have no side effects. They are hoisted as a whole child of the
    /// expressions on the way to it (a field, an argument or an operand), and a borrowed place
    /// such as the receiver of `get().v.push(x?)` keeps its place and hoists only its parts.
    ///
    /// Nothing is hoisted from inside `&&`, `||`, `if` and `match` in expressions, even from the
    /// parts evaluated first, to keep the shape of the conditions; a `return` in them is emitted
    /// as an exception. `while` whose condition has something to hoist is made a `loop` with a
    /// `let .. else { break }` or `if !c { break }` at the start of the body.
    pub struct HoistStatementForms;
);

impl MutatingEirVisitor for HoistStatementForms<'_, '_> {
    type Break = Infallible;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        expr.accept_children_mut(self)?;
        match expr {
            Expr::MacroStmts(stmts) => {
                let stmts = stmts.as_mut();
                self.hoist_in_block(&mut stmts.statements, &mut stmts.tail_expr);
            }
            // `|x| f(x?)` → `|x| { let tmp = ..; f(tmp) }`
            Expr::ClosureExpr(closure) if !matches!(closure.body(), Expr::BlockExpr(_)) => {
                let body = &mut closure.as_mut().body;
                let hoisted = self.hoist_in_top(body);
                if !hoisted.is_empty() {
                    let b = SyntheticBuilder::new(&self.eir_sem, None);
                    let inner = take_expr(body);
                    *body = b.block_expr(hoisted, Some(inner));
                }
            }
            Expr::WhileExpr(while_expr) => {
                let condition = &mut while_expr.as_mut().condition;
                if contains_statement_form(condition) {
                    self.while_to_loop(expr);
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn visit_block_expr(&mut self, block: &mut BlockExpr) -> ControlFlow<Self::Break> {
        block.accept_children_mut(self)?;
        let block = block.as_mut();
        self.hoist_in_block(&mut block.statements, &mut block.tail_expr);
        ControlFlow::Continue(())
    }
}

impl<'db> HoistStatementForms<'_, 'db> {
    /// `'l: while let pat = e { body }` → `'l: loop { let pat = e else { break }; body }`, and
    /// `'l: while c { body }` → `'l: loop { if !c { break } body }`, to hoist from the condition
    /// as from a statement.
    fn while_to_loop(&self, expr: &mut Expr) {
        let Expr::WhileExpr(while_expr) = &*expr else {
            unreachable!()
        };
        let bool_ty = (self.eir_sem.type_of_expr_opt(while_expr.condition())).map(|i| i.original);
        let Some(ty) = self
            .eir_sem
            .type_of_expr_opt(expr)
            .map(|info| info.original)
        else {
            return;
        };
        if bool_ty.is_none() && !matches!(while_expr.condition(), Expr::LetExpr(_)) {
            return;
        }
        let origin = match expr.node_info() {
            NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
            _ => None,
        };
        let b = SyntheticBuilder::new(&self.eir_sem, origin);
        let Expr::WhileExpr(while_expr) = take_expr(expr) else {
            unreachable!()
        };
        let while_expr = while_expr.into_inner();
        let break_block = b.block(vec![], Some(b.break_expr()));
        let mut guard = match while_expr.condition {
            Expr::LetExpr(let_expr) => {
                let let_expr = let_expr.into_inner();
                b.let_else_stmt(let_expr.pat, let_expr.expr, break_block)
            }
            condition => {
                let condition = b.not_expr(condition, bool_ty.unwrap());
                b.expr_stmt(b.if_expr(condition, break_block, ty.clone()))
            }
        };
        let mut body = while_expr.loop_body;
        let mut statements = self.hoist_in_stmt(&mut guard);
        statements.push(guard);
        statements.extend(super::take_eir(&mut body.as_mut().statements).into_vec());
        body.as_mut().statements = statements.into();

        *expr = b.loop_expr(while_expr.label, body, ty);
    }

    fn hoist_in_block(&self, statements: &mut ChildrenContainer<Stmt>, tail: &mut Option<Expr>) {
        let mut result = Vec::new();
        for mut stmt in super::take_eir(statements).into_vec() {
            result.extend(self.hoist_in_stmt(&mut stmt));
            result.push(stmt);
        }
        if let Some(tail) = tail {
            result.extend(self.hoist_in_top(tail));
        }
        *statements = result.into();
    }

    /// The statements to insert before the statement.
    fn hoist_in_stmt(&self, stmt: &mut Stmt) -> Vec<Stmt> {
        match stmt {
            Stmt::LetStmt(let_stmt) => {
                // `ExpandBlockExpr` does not make `let .. else` statements: the initializer
                // itself is hoisted if needed
                let is_let_else = let_stmt.let_else().is_some();
                match &mut let_stmt.as_mut().initializer {
                    Some(initializer) if is_let_else => self.hoist_in_expr(initializer),
                    Some(initializer) => self.hoist_in_top(initializer),
                    None => vec![],
                }
            }
            Stmt::ExprStmt(expr_stmt) => self.hoist_in_top(&mut expr_stmt.as_mut().expr),
            Stmt::Item(_) | Stmt::Static(_) => vec![],
        }
    }

    /// The statements to insert before the statement whose expression is `expr`.
    fn hoist_in_top(&self, expr: &mut Expr) -> Vec<Stmt> {
        self.hoist_with(expr, true)
    }

    /// Same as [`Self::hoist_in_top`], but `expr` is not at a position handled as a statement.
    fn hoist_in_expr(&self, expr: &mut Expr) -> Vec<Stmt> {
        self.hoist_with(expr, false)
    }

    fn hoist_with(&self, expr: &mut Expr, is_top: bool) -> Vec<Stmt> {
        let mut hoister = Hoister {
            sem: &self.eir_sem,
            db: self.db,
            hoisted: vec![],
        };
        if is_top {
            hoister.top(expr);
            self.hoist_in_arms(expr);
        } else {
            hoister.walk(expr);
        }

        let mut result = Vec::new();
        for mut stmt in hoister.hoisted {
            // the hoisted expression may have more to hoist in its first evaluated part
            result.extend(self.hoist_in_stmt(&mut stmt));
            result.push(stmt);
        }
        result
    }
}

impl HoistStatementForms<'_, '_> {
    /// Hoists in the arms of a `match` at a position handled as a statement (a C# switch
    /// statement) to the arms, making them blocks:
    /// `A => Ok(f(x?))` → `A => { let tmp = ..; Ok(f(tmp)) }`.
    /// Arms that are blocks are handled as blocks.
    fn hoist_in_arms(&self, expr: &mut Expr) {
        match expr {
            Expr::MatchExpr(match_expr) => {
                let arms = match_expr.as_mut().match_arm_list.as_mut();
                for arm in arms.arms.as_mut().iter_mut() {
                    let arm_expr = &mut arm.as_mut().expr;
                    if matches!(arm_expr, Expr::BlockExpr(_)) {
                        continue;
                    }
                    let hoisted = self.hoist_in_top(arm_expr);
                    if !hoisted.is_empty() {
                        let b = SyntheticBuilder::new(&self.eir_sem, None);
                        let inner = take_expr(arm_expr);
                        *arm_expr = b.block_expr(hoisted, Some(inner));
                    }
                }
            }
            // the same positions as `Hoister::top`
            Expr::ReturnExpr(return_expr) => {
                if let Some(value) = &mut return_expr.as_mut().expr {
                    self.hoist_in_arms(value)
                }
            }
            Expr::BreakExpr(break_expr) => {
                if let Some(value) = &mut break_expr.as_mut().expr {
                    self.hoist_in_arms(value)
                }
            }
            Expr::BinExpr(bin_expr)
                if bin_expr.op_kind() == (BinaryOp::Assignment { op: None }) =>
            {
                self.hoist_in_arms(&mut bin_expr.as_mut().rhs)
            }
            _ => {}
        }
    }
}

struct Hoister<'a, 'db> {
    sem: &'a EirSemantics<'db>,
    db: &'db dyn hir::db::HirDatabase,
    hoisted: Vec<Stmt>,
}

impl<'db> Hoister<'_, 'db> {
    /// `expr` is at a position where the statement form is already handled.
    fn top(&mut self, expr: &mut Expr) {
        match expr {
            // `ExpandBlockExpr` or `ImplicitReturns` handles these as statements: only their
            // first evaluated part is in the expression
            Expr::MatchExpr(match_expr) => self.walk(&mut match_expr.as_mut().expr),
            Expr::IfExpr(if_expr) => self.walk(&mut if_expr.as_mut().condition),
            Expr::ReturnExpr(return_expr) => {
                if let Some(value) = &mut return_expr.as_mut().expr {
                    self.top(value)
                }
            }
            Expr::BinExpr(bin_expr)
                if bin_expr.op_kind() == (BinaryOp::Assignment { op: None }) =>
            {
                // the value is evaluated before the place
                self.top(&mut bin_expr.as_mut().rhs)
            }
            // the value is returned or assigned
            Expr::BreakExpr(break_expr) => {
                if let Some(value) = &mut break_expr.as_mut().expr {
                    self.top(value)
                }
            }
            Expr::ForExpr(for_expr) => self.walk(&mut for_expr.as_mut().iterable),
            Expr::BlockExpr(_)
            | Expr::TryCatchExpr(_)
            | Expr::MacroStmts(_)
            | Expr::LoopExpr(_)
            | Expr::WhileExpr(_)
            | Expr::ContinueExpr(_) => {}
            _ => self.walk(expr),
        }
    }

    /// Hoists the expressions that need the statement form in the unconditionally evaluated
    /// part of the expression. Children evaluated before such an expression are hoisted too
    /// unless they have no side effects, to keep the evaluation order.
    fn walk(&mut self, expr: &mut Expr) {
        if is_statement_form(expr) {
            self.hoist(expr);
            return;
        }
        let mut children = ordered_children(expr);
        let Some(last) = children
            .iter_mut()
            .rposition(|c| contains_statement_form(c))
        else {
            return;
        };
        let mut children = children.drain(..=last);
        let last = children.next_back().unwrap();
        for child in children {
            self.spill(child);
        }
        self.walk(last);
    }

    /// Hoists the value of the expression if it may have side effects.
    fn spill(&mut self, expr: &mut Expr) {
        if self.is_pure(expr) {
            return;
        }
        if self.is_autoref(expr) {
            // borrowed: hoisting the value would copy it, so hoist the parts of the place
            self.spill_place(expr)
        } else {
            self.hoist(expr)
        }
    }

    /// Hoists the parts of the place expression that may have side effects.
    fn spill_place(&mut self, expr: &mut Expr) {
        match expr {
            Expr::PathExpr(_) => {}
            Expr::FieldExpr(field) => self.spill_place(&mut field.as_mut().expr),
            Expr::IndexExpr(index) => {
                let index = index.as_mut();
                self.spill_place(&mut index.base);
                self.spill(&mut index.index);
            }
            Expr::PrefixExpr(prefix) if prefix.op_kind() == UnaryOp::Deref => {
                self.spill(&mut prefix.as_mut().expr)
            }
            // a temporary value
            _ => self.hoist(expr),
        }
    }

    fn hoist(&mut self, expr: &mut Expr) {
        let Some(info) = self.sem.type_of_expr_opt(expr) else {
            // Not hoisting would change the evaluation order. The marker (written as
            // `id(expr)`, see emitter/drop.rs) makes the C# build fail here.
            let id = "r2cs_unsupported_hoist_without_type";
            crate::codegen::diagnostics::error(
                id,
                "an expression to evaluate first whose type is unknown",
                self.sem.location(&*expr),
            );
            let inner = super::take_eir(expr);
            *expr = Expr::from(crate::new_eir_node!(DropTrackExpr {
                scope: DropDecl::Unsupported(id),
                expr: inner,
                node_info: NodeInfo::None,
            }));
            return;
        };
        let origin = match expr.node_info() {
            NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
            NodeInfo::Synthetic(id) => self.sem.synthetic(id).origin,
            NodeInfo::None => None,
        };
        let b = SyntheticBuilder::new(self.sem, origin);
        // the call of a function returning `()` is a statement (`void`)
        if info.original.is_unit() {
            let value = std::mem::replace(expr, b.unit_expr(info.original));
            self.hoisted.push(b.expr_stmt(value));
            return;
        }
        let (pat, binding) = b.binding_pat("tmp", info.original.clone());
        let value = std::mem::replace(expr, b.binding_expr_replacing(binding, info));
        self.hoisted.push(b.let_stmt(pat, value));
    }

    /// Whether evaluating the expression has no side effects, and its value does not change if
    /// it is evaluated before the expressions after it.
    fn is_pure(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Literal(_) | Expr::ClosureExpr(_) => true,
            // the name of a C# function (`Asserts.assert`)
            Expr::RawCodeExpr(_) if self.sem.type_of_expr_opt(expr).is_none() => true,
            Expr::PathExpr(path) => match self.sem.resolve_path_binding(path.path()) {
                // a `mut` local may be changed by the expressions after it, unless it is borrowed
                Some(Binding::Local(local)) => !local.is_mut(self.db) || self.is_autoref(expr),
                Some(Binding::Synthetic(_)) | None => true,
            },
            Expr::FieldExpr(field) => {
                self.is_pure(field.expr()) || (self.is_autoref(expr) && self.is_place(field.expr()))
            }
            Expr::RefExpr(r) => self.is_place(r.expr()) || self.is_pure(r.expr()),
            Expr::PrefixExpr(e) => self.is_pure(e.expr()),
            Expr::CastExpr(e) => self.is_pure(e.expr()),
            Expr::TupleExpr(e) => e.fields().all(|e| self.is_pure(e)),
            Expr::ArrayElementListExpr(e) => e.elements().all(|e| self.is_pure(e)),
            _ => false,
        }
    }

    fn is_place(&self, expr: &Expr) -> bool {
        match expr {
            Expr::PathExpr(_) => true,
            Expr::FieldExpr(field) => self.is_place(field.expr()),
            _ => false,
        }
    }

    /// Whether the expression is borrowed by an adjustment, such as the receiver of `v.push(x)`.
    fn is_autoref(&self, expr: &Expr) -> bool {
        self.sem.type_of_expr_opt(expr).is_some_and(|info| {
            !info.original.is_reference() && info.adjusted.is_some_and(|ty| ty.is_reference())
        })
    }
}

fn is_statement_form(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::MatchExpr(_) | Expr::IfExpr(_) | Expr::BlockExpr(_) | Expr::TryCatchExpr(_)
    ) && needs_statement_form(expr)
}

/// Whether [`Hoister::walk`] hoists something in the expression.
fn contains_statement_form(expr: &mut Expr) -> bool {
    is_statement_form(expr)
        || ordered_children(expr)
            .into_iter()
            .any(contains_statement_form)
}

/// The children of the expression in the evaluation order, where the statement forms in them
/// may be hoisted.
///
/// Empty for `if` and `match`, whose parts are evaluated conditionally; for assignments, whose place is
/// evaluated after the value; and for those not handled.
fn ordered_children(expr: &mut Expr) -> Vec<&mut Expr> {
    match expr {
        Expr::CallExpr(call) => {
            let call = call.as_mut();
            std::iter::once(&mut call.expr)
                .chain(call.arg_list.as_mut().args.as_mut().iter_mut())
                .collect()
        }
        Expr::RecordExpr(record) => {
            let list = record.as_mut().record_expr_field_list.as_mut();
            let spread = list.spread.as_mut();
            (list.fields.as_mut().iter_mut())
                .map(|field| &mut field.as_mut().expr)
                .chain(spread)
                .collect()
        }
        Expr::BinExpr(bin_expr) => match bin_expr.op_kind() {
            // only the part evaluated first
            BinaryOp::LogicOp(_) => vec![&mut bin_expr.as_mut().lhs],
            BinaryOp::Assignment { .. } => vec![],
            _ => {
                let bin_expr = bin_expr.as_mut();
                vec![&mut bin_expr.lhs, &mut bin_expr.rhs]
            }
        },
        Expr::IndexExpr(index) => {
            let index = index.as_mut();
            vec![&mut index.base, &mut index.index]
        }
        Expr::AwaitExpr(e) => vec![&mut e.as_mut().expr],
        Expr::CastExpr(e) => vec![&mut e.as_mut().expr],
        Expr::FieldExpr(e) => vec![&mut e.as_mut().expr],
        Expr::PrefixExpr(e) => vec![&mut e.as_mut().expr],
        Expr::RefExpr(e) => vec![&mut e.as_mut().expr],
        Expr::LetExpr(e) => vec![&mut e.as_mut().expr],
        Expr::DropTrackExpr(e) => vec![&mut e.as_mut().expr],
        Expr::DropCloseExpr(e) => vec![&mut e.as_mut().expr],
        Expr::DropMoveExpr(e) => vec![&mut e.as_mut().expr],
        Expr::PinExpr(e) => vec![&mut e.as_mut().expr],
        Expr::ResultConvExpr(e) => vec![&mut e.as_mut().expr],
        Expr::TupleExpr(e) => e.as_mut().fields.as_mut().iter_mut().collect(),
        Expr::ArrayElementListExpr(e) => e.as_mut().elements.as_mut().iter_mut().collect(),
        Expr::VecListExpr(e) => e.as_mut().elements.as_mut().iter_mut().collect(),
        Expr::RangeExpr(range) => {
            let range = range.as_mut();
            range.start.iter_mut().chain(range.end.iter_mut()).collect()
        }
        _ => vec![],
    }
}

fn take_expr(expr: &mut Expr) -> Expr {
    super::take_eir(expr)
}
