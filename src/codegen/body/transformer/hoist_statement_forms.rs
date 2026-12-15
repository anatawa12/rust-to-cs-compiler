use crate::codegen::body::eir::*;
use crate::codegen::body::transformer::needs_statement_form;
use crate::codegen::body::{Binding, EirSemantics};
use std::convert::Infallible;
use std::mem::take;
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
    /// To keep the evaluation order and the shape of the rest of the expression, it is hoisted
    /// only when everything evaluated before it in the statement has no side effects (or is
    /// hoisted). Others, and those in conditionally evaluated places (the right of `&&`, the
    /// arms of a `match`, `while` conditions), are kept: a `return` in them is emitted as an
    /// exception.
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
            barrier: false,
            hoisted: vec![],
        };
        if is_top {
            hoister.top(expr);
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

struct Hoister<'a, 'db> {
    sem: &'a EirSemantics<'db>,
    db: &'db dyn hir::db::HirDatabase,
    /// Something with side effects is evaluated: nothing after it can be hoisted.
    barrier: bool,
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
            Expr::ForExpr(for_expr) => self.walk(&mut for_expr.as_mut().iterable),
            Expr::BlockExpr(_)
            | Expr::MacroStmts(_)
            | Expr::LoopExpr(_)
            | Expr::WhileExpr(_)
            | Expr::BreakExpr(_)
            | Expr::ContinueExpr(_) => {}
            _ => self.walk(expr),
        }
    }

    /// Visits the expression in the evaluation order.
    fn walk(&mut self, expr: &mut Expr) {
        if self.barrier {
            return;
        }
        if matches!(
            expr,
            Expr::MatchExpr(_) | Expr::IfExpr(_) | Expr::BlockExpr(_)
        ) && needs_statement_form(expr)
        {
            self.hoist(expr);
            return;
        }

        match expr {
            Expr::CallExpr(call) => {
                let call = call.as_mut();
                self.walk(&mut call.expr);
                for arg in call.arg_list.as_mut().args.as_mut() {
                    self.walk(arg);
                }
            }
            Expr::RecordExpr(record) => {
                let list = record.as_mut().record_expr_field_list.as_mut();
                for field in list.fields.as_mut() {
                    self.walk(&mut field.as_mut().expr);
                }
                if let Some(spread) = &mut list.spread {
                    self.walk(spread);
                }
            }
            Expr::BinExpr(bin_expr) => match bin_expr.op_kind() {
                BinaryOp::LogicOp(_) => {
                    // the right is evaluated conditionally
                    self.walk(&mut bin_expr.as_mut().lhs);
                    self.barrier = true;
                }
                BinaryOp::Assignment { .. } => self.barrier = true,
                _ => {
                    let bin_expr = bin_expr.as_mut();
                    self.walk(&mut bin_expr.lhs);
                    self.walk(&mut bin_expr.rhs);
                }
            },
            Expr::IndexExpr(index) => {
                let index = index.as_mut();
                self.walk(&mut index.base);
                self.walk(&mut index.index);
            }
            Expr::AwaitExpr(e) => self.walk(&mut e.as_mut().expr),
            Expr::CastExpr(e) => self.walk(&mut e.as_mut().expr),
            Expr::FieldExpr(e) => self.walk(&mut e.as_mut().expr),
            Expr::PrefixExpr(e) => self.walk(&mut e.as_mut().expr),
            Expr::RefExpr(e) => self.walk(&mut e.as_mut().expr),
            Expr::LetExpr(e) => self.walk(&mut e.as_mut().expr),
            Expr::TupleExpr(e) => e
                .as_mut()
                .fields
                .as_mut()
                .iter_mut()
                .for_each(|e| self.walk(e)),
            Expr::ArrayElementListExpr(e) => {
                (e.as_mut().elements.as_mut().iter_mut()).for_each(|e| self.walk(e))
            }
            Expr::VecListExpr(e) => {
                (e.as_mut().elements.as_mut().iter_mut()).for_each(|e| self.walk(e))
            }
            Expr::RangeExpr(range) => {
                let range = range.as_mut();
                if let Some(start) = &mut range.start {
                    self.walk(start);
                }
                if let Some(end) = &mut range.end {
                    self.walk(end);
                }
            }
            // conditional: only the first evaluated part
            Expr::MatchExpr(match_expr) => self.walk(&mut match_expr.as_mut().expr),
            Expr::IfExpr(if_expr) => self.walk(&mut if_expr.as_mut().condition),
            _ => {}
        }

        if !self.is_pure(expr) {
            self.barrier = true;
        }
    }

    fn hoist(&mut self, expr: &mut Expr) {
        let Some(info) = self.sem.type_of_expr_opt(expr) else {
            self.barrier = true;
            return;
        };
        let origin = match expr.node_info() {
            NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
            NodeInfo::Synthetic(id) => self.sem.synthetic(id).origin,
            NodeInfo::None => None,
        };
        let b = SyntheticBuilder::new(self.sem, origin);
        let (pat, binding) = b.binding_pat("tmp", info.original.clone());
        let value = std::mem::replace(expr, b.binding_expr_replacing(binding, info));
        self.hoisted.push(b.let_stmt(pat, value));
    }

    /// Whether evaluating the expression has no side effects, and its value does not change if
    /// it is evaluated before the expressions after it.
    fn is_pure(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Literal(_) | Expr::ClosureExpr(_) => true,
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

fn take_expr(expr: &mut Expr) -> Expr {
    super::take_eir(expr)
}
