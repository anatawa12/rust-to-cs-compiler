use super::eir::*;
use crate::codegen::body::transformer::needs_statement_form;
use crate::new_eir_node;
use std::mem::{replace, take};
use std::ops::ControlFlow;
use std::ops::ControlFlow::Break;
use std::ops::ControlFlow::Continue;
use tracing::trace;

def_transformer!(
    pub struct ImplicitReturns;
);

impl MutatingEirVisitor for ImplicitReturns<'_, '_> {
    type Break = std::convert::Infallible;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        if let Some(ref mut body) = f.as_mut().body {
            let _ = body.accept_mut(&mut ImplicitReturnsImpl::new(self.cg));
        }
        f.accept_children_mut(self)
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        match expr {
            Expr::BlockExpr(block_expr)
                if let Some(
                    BlockModifier::Async | BlockModifier::Gen | BlockModifier::AsyncGen,
                ) = block_expr.modifier() =>
            {
                let block_expr = block_expr.as_mut();
                visit_block_like(
                    &mut ImplicitReturnsImpl::new(self.cg),
                    &mut block_expr.statements,
                    &mut block_expr.tail_expr,
                )
            }
            Expr::ClosureExpr(closure) => {
                let body = &mut closure.as_mut().body;
                if needs_statement_form(body) || matches!(body, Expr::BlockExpr(_)) {
                    let emitted_return = body
                        .accept_mut(&mut ImplicitReturnsImpl::new(self.cg))
                        .break_value()
                        .unwrap_or_default();
                    if !matches!(body, Expr::BlockExpr(_)) && emitted_return {
                        replace_node!(
                            body as expr = {
                                Expr::BlockExpr(new_eir_node!(BlockExpr {
                                    modifier: None,
                                    statements: vec![Stmt::ExprStmt(new_eir_node!(ExprStmt {
                                        expr,
                                        node_info: NodeInfo::None,
                                    }))]
                                    .into(),
                                    tail_expr: None,
                                    node_info: NodeInfo::None,
                                }))
                            }
                        );
                    }
                }
            }
            Expr::WhileExpr(w) => {
                visit_non_returning_block(&mut w.as_mut().loop_body);
            }
            Expr::ForExpr(w) => {
                visit_non_returning_block(&mut w.as_mut().loop_body);
            }
            _ => {}
        }

        let _ = expr.accept_children_mut(self);

        if let Expr::MacroStmts(block) = expr {
            visit_statements(self, &mut block.as_mut().statements)
        }

        Continue(())
    }

    fn visit_block_expr(&mut self, block: &mut BlockExpr) -> ControlFlow<Self::Break> {
        let _ = block.accept_children_mut(self);

        visit_statements(self, &mut block.as_mut().statements);

        Continue(())
    }

    fn visit_stmt(&mut self, stmt: &mut Stmt) -> ControlFlow<Self::Break> {
        if let Stmt::ExprStmt(expr) = stmt
            && let Expr::ReturnExpr(return_expr) = &mut expr.as_mut().expr
        {
            let return_expr = return_expr.as_mut();
            if let Some(value) = &mut return_expr.expr {
                let emitted_return = value
                    .accept_mut(&mut ImplicitReturnsImpl::new(self.cg))
                    .break_value()
                    .unwrap_or_default();

                if emitted_return {
                    let value = replace(value, super::ReplaceDefault::replace_default());
                    expr.as_mut().expr = value;
                }
            }
        }
        if let Stmt::ExprStmt(expr) = stmt
            && let Expr::BlockExpr(block_expr) = &mut expr.as_mut().expr
        {
            visit_non_returning_block(block_expr);
        }

        stmt.accept_children_mut(self)
    }
}

fn visit_non_returning_block(block: &mut BlockExpr) {
    if let Some(expr) = take(&mut block.as_mut().tail_expr) {
        let statements = &mut block.as_mut().statements;
        replace_node!(
            statements as stmts = {
                let mut vec = stmts.into_vec();
                vec.push(Stmt::ExprStmt(new_eir_node!(ExprStmt {
                    expr,
                    node_info: NodeInfo::None,
                })));
                vec.into()
            }
        )
    }
}

fn visit_statements(visitor: &mut ImplicitReturns, statements: &mut ChildrenContainer<Stmt>) {
    let mut as_vec = replace(statements, vec![].into()).into_vec();

    let mut i = 0;
    while i < as_vec.len() {
        if let Stmt::ExprStmt(expr) = &mut as_vec[i]
            && let Expr::ReturnExpr(return_expr) = &mut expr.as_mut().expr
            && let Some(value) = &mut return_expr.as_mut().expr
            && visitor.eir_sem.type_of_expr(value).adjusted().is_unit()
        {
            trace!(
                "returning unit value(0) at {}",
                visitor.eir_sem.location(value)
            );
            let value = return_expr.as_mut().expr.take().unwrap();
            as_vec.insert(
                i,
                Stmt::ExprStmt(new_eir_node!(ExprStmt {
                    expr: value,
                    node_info: NodeInfo::None,
                })),
            );
        }

        i += 1;
    }

    *statements = as_vec.into();
}

def_transformer!(
    /// Note: Only returning exprs will be 'visited' by this transformer.
    ///
    /// Continue means the expression has a value.
    /// Break(true) means the inner expression has a return stmt in it.
    pub struct ImplicitReturnsImpl;
);

impl MutatingEirVisitor for ImplicitReturnsImpl<'_, '_> {
    type Break = bool;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        match expr {
            Expr::RawCodeExpr(raw_code) if raw_code.divergent() => Break(true),
            Expr::PanicExpr(_) => Break(true),
            Expr::BlockExpr(block) => self.visit_block_expr(block),
            Expr::MacroStmts(block) => {
                let block = block.as_mut();
                visit_block_like(self, &mut block.statements, &mut block.tail_expr);
                Break(true)
            }
            Expr::ForExpr(_) => Break(true),
            Expr::WhileExpr(_) => Break(true),
            Expr::LoopExpr(loop_expr) => {
                // the value of the loop is returned: so are the values of its `break`s
                loop_breaks_to_returns(loop_expr);
                Break(true)
            }
            Expr::IfExpr(if_expr) => self.visit_if_expr(if_expr),
            Expr::TryCatchExpr(try_catch) => {
                let try_catch = try_catch.as_mut();
                let _ = try_catch.try_block.accept_mut(self);
                let _ = try_catch.handler.accept_mut(self);
                Break(true)
            }
            Expr::MatchExpr(match_expr) => {
                let match_expr = match_expr.as_mut();
                for arm in match_expr.match_arm_list.as_mut().arms.iter_mut() {
                    let emitted_return = (arm.as_mut().expr.accept_mut(self))
                        .break_value()
                        .unwrap_or_default();
                    if !emitted_return {
                        let expr = &mut arm.as_mut().expr;
                        replace_node!(
                            expr as inner = Expr::ReturnExpr(new_eir_node!(ReturnExpr {
                                expr: Some(inner),
                                node_info: NodeInfo::None,
                            }))
                        )
                    }
                }
                Break(true)
            }
            // diverging: no value to return
            Expr::ReturnExpr(_) | Expr::ContinueExpr(_) | Expr::BreakExpr(_) => Break(true),
            _ => Continue(()),
        }
    }

    fn visit_block_expr(&mut self, block: &mut BlockExpr) -> ControlFlow<Self::Break> {
        if matches!(
            block.modifier(),
            Some(BlockModifier::Const | BlockModifier::Unsafe | BlockModifier::Label(_)) | None
        ) {
            block_breaks_to_returns(block);
            let block = block.as_mut();
            visit_block_like(self, &mut block.statements, &mut block.tail_expr);
            Break(true)
        } else {
            Continue(())
        }
    }

    fn visit_if_expr(&mut self, if_expr: &mut IfExpr) -> ControlFlow<Self::Break> {
        let if_expr = if_expr.as_mut();
        let _ = if_expr.then_branch.accept_mut(self);
        if let Some(else_branch) = &mut if_expr.else_branch {
            let _ = else_branch.accept_mut(self);
        }
        Break(true)
    }
}

fn visit_block_like(
    visitor: &mut ImplicitReturnsImpl<'_, '_>,
    statements_stmts: &mut ChildrenContainer<Stmt>,
    tail_expr: &mut Option<Expr>,
) {
    let mut statements = replace(statements_stmts, vec![].into()).into_vec();
    if let Some(mut tail_expr) = take(tail_expr) {
        let emitted_return = tail_expr
            .accept_mut(visitor)
            .break_value()
            .unwrap_or_default();
        if emitted_return {
            statements.push(Stmt::from(new_eir_node!(ExprStmt {
                expr: tail_expr,
                node_info: NodeInfo::None,
            })));
        } else {
            trace!(
                "generating return at {}",
                visitor.eir_sem.location(&tail_expr)
            );
            statements.push(Stmt::from(new_eir_node!(ExprStmt {
                expr: Expr::ReturnExpr(new_eir_node!(ReturnExpr {
                    expr: Some(tail_expr),
                    node_info: NodeInfo::None,
                })),
                node_info: NodeInfo::None,
            })));
        }
    } else {
        if statements.iter().any(|x| {
            if let Stmt::ExprStmt(expr) = x {
                visitor.eir_sem.is_divergent(&expr.expr())
            } else {
                false
            }
        }) {
            trace!("generating unnecessarily orphan return");
        } else {
            trace!("generating orphan return");
            statements.push(Stmt::from(new_eir_node!(ExprStmt {
                expr: Expr::ReturnExpr(new_eir_node!(ReturnExpr {
                    expr: None,
                    node_info: NodeInfo::None,
                })),
                node_info: NodeInfo::None,
            })));
        }
    }
    *statements_stmts = statements.into();
}

/// What to do with the `break`s of a loop or a labeled block.
enum BreakAction<'a> {
    /// Only find them.
    Find,
    /// The value of the loop or the block is returned: the `break`s with a value are `return`s (in C#
    /// neither has a value).
    Return,
    /// The value is assigned: `break 'l value` is `break 'l target = value`.
    Assign(&'a Expr),
}

/// Finds and converts the `break`s of a loop or a labeled block.
struct Breaks<'a> {
    label: Option<String>,
    /// Whether it is a loop, which `break` without a label can leave.
    is_loop: bool,
    /// The number of the loops inside that the current node is in.
    depth: usize,
    action: BreakAction<'a>,
    /// Whether a `break` is left.
    found: bool,
}

impl<'a> Breaks<'a> {
    fn of_loop(loop_expr: &LoopExpr, action: BreakAction<'a>) -> Self {
        let label = (loop_expr.label()).map(|l| l.lifetime().unwrap().text().to_string());
        Self { label, is_loop: true, depth: 0, action, found: false }
    }

    fn of_block(label: &Label, action: BreakAction<'a>) -> Self {
        let label = Some(label.lifetime().unwrap().text().to_string());
        Self { label, is_loop: false, depth: 0, action, found: false }
    }
}

/// Makes the `break`s of the loop with a value into `return`s.
pub(crate) fn loop_breaks_to_returns(loop_expr: &mut LoopExpr) {
    let mut breaks = Breaks::of_loop(loop_expr, BreakAction::Return);
    let _ = (loop_expr.as_mut().loop_body).accept_mut(&mut breaks);
}

/// Whether the loop can end with a `break` (C# needs a value returned after it otherwise).
pub(crate) fn loop_can_break(loop_expr: &LoopExpr) -> bool {
    let mut breaks = Breaks::of_loop(loop_expr, BreakAction::Find);
    let _ = loop_expr.loop_body().clone().accept_mut(&mut breaks);
    breaks.found
}

/// Makes the `break`s of the labeled block, whose value is returned, into `return`s, and the block
/// one without the label.
pub(crate) fn block_breaks_to_returns(block: &mut BlockExpr) {
    if let Some(BlockModifier::Label(label)) = block.modifier() {
        let _ = block.accept_children_mut(&mut Breaks::of_block(&label, BreakAction::Return));
        block.as_mut().modifier = None;
    }
}

/// Makes the values of the `break`s of the block, if it is labeled, assignments to the target.
pub(crate) fn block_breaks_to_assignments(block: &mut BlockExpr, target: &Expr) {
    if let Some(BlockModifier::Label(label)) = block.modifier() {
        let _ = block.accept_children_mut(&mut Breaks::of_block(&label, BreakAction::Assign(target)));
    }
}

/// Whether a `break` leaves the labeled block.
pub(crate) fn block_can_break(block: &BlockExpr, label: &Label) -> bool {
    let mut breaks = Breaks::of_block(label, BreakAction::Find);
    let _ = block.clone().accept_children_mut(&mut breaks);
    breaks.found
}

impl MutatingEirVisitor for Breaks<'_> {
    type Break = std::convert::Infallible;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        match expr {
            Expr::LoopExpr(_) | Expr::WhileExpr(_) | Expr::ForExpr(_) => {
                self.depth += 1;
                let _ = expr.accept_children_mut(self);
                self.depth -= 1;
                return Continue(());
            }
            // a new body: `break` cannot go to the loops outside
            Expr::ClosureExpr(_) => return Continue(()),
            Expr::BlockExpr(block)
                if matches!(
                    block.modifier(),
                    Some(BlockModifier::Async | BlockModifier::Gen | BlockModifier::AsyncGen)
                ) =>
            {
                return Continue(());
            }
            _ => {}
        }
        let _ = expr.accept_children_mut(self);
        if let Expr::BreakExpr(break_expr) = expr
            && match break_expr.lifetime() {
                Some(lifetime) => self.label.as_deref() == Some(&*lifetime.text().to_string()),
                None => self.is_loop && self.depth == 0,
            }
        {
            if let BreakAction::Assign(target) = self.action
                && let Some(value) = &mut break_expr.as_mut().expr
            {
                super::block_expr::tail_expr_to_assignment(value, target);
            }
            if matches!(self.action, BreakAction::Return) && (!self.is_loop || break_expr.expr().is_some()) {
                let value = break_expr.as_mut().expr.take();
                *expr = Expr::ReturnExpr(new_eir_node!(ReturnExpr {
                    expr: value,
                    node_info: NodeInfo::None,
                }));
            } else {
                self.found = true;
            }
        }
        Continue(())
    }
}
