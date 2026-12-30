use crate::codegen::body::eir::*;
use std::convert::Infallible;
use std::mem::take;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer gives a label to unlabeled `break` inside a `match` in a loop, and to
    /// the loop if it has no label.
    ///
    /// A `match` in statement position is a C# switch statement, where an unlabeled `break`
    /// exits the switch instead of the loop. C# 15 `break label;` breaks the loop.
    /// `continue` is not changed: it continues the loop in C# switch statements too. A labeled
    /// block is a C# loop (`do { .. } while (false)`), where both need the label.
    pub struct LabelBreaks;
);

impl MutatingEirVisitor for LabelBreaks<'_, '_> {
    type Break = Infallible;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        f.accept_children_mut(&mut LabelBreaksImpl::default())
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        expr.accept_mut(&mut LabelBreaksImpl::default())
    }
}

#[derive(Default)]
struct LabelBreaksImpl {
    /// The loops enclosing the current node, innermost last.
    loops: Vec<LoopFrame>,
    /// The number of generated labels, to make them unique in the body.
    generated: usize,
}

struct LoopFrame {
    /// The label of the loop: the one in the source, or the generated one.
    label: Option<Lifetime>,
    /// Whether the label is generated and should be set to the loop.
    generated: bool,
    /// The number of `match` the current node is in, inside the loop.
    match_depth: usize,
    /// The number of labeled blocks the current node is in, inside the loop.
    block_depth: usize,
}

impl MutatingEirVisitor for LabelBreaksImpl {
    type Break = Infallible;

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        let label = match expr {
            Expr::LoopExpr(l) => Some(l.label()),
            Expr::WhileExpr(l) => Some(l.label()),
            Expr::ForExpr(l) => Some(l.label()),
            _ => None,
        };

        if let Some(label) = label {
            self.loops.push(LoopFrame {
                label: label.map(|l| l.lifetime().unwrap()),
                generated: false,
                match_depth: 0,
                block_depth: 0,
            });
            expr.accept_children_mut(self)?;
            let frame = self.loops.pop().unwrap();
            if frame.generated {
                let label = Some(make_label(&frame.label.unwrap()));
                match expr {
                    Expr::LoopExpr(l) => l.as_mut().label = label,
                    Expr::WhileExpr(l) => l.as_mut().label = label,
                    Expr::ForExpr(l) => l.as_mut().label = label,
                    _ => unreachable!(),
                }
            }
            return ControlFlow::Continue(());
        }

        match expr {
            Expr::MatchExpr(_) => {
                if let Some(frame) = self.loops.last_mut() {
                    frame.match_depth += 1;
                }
                expr.accept_children_mut(self)?;
                if let Some(frame) = self.loops.last_mut() {
                    frame.match_depth -= 1;
                }
            }
            Expr::BlockExpr(block) if matches!(block.modifier(), Some(BlockModifier::Label(_))) => {
                if let Some(frame) = self.loops.last_mut() {
                    frame.block_depth += 1;
                }
                expr.accept_children_mut(self)?;
                if let Some(frame) = self.loops.last_mut() {
                    frame.block_depth -= 1;
                }
            }
            // a new body: `break` cannot go to the loops outside
            Expr::ClosureExpr(_) => self.visit_new_body(expr)?,
            Expr::BlockExpr(block)
                if matches!(
                    block.modifier(),
                    Some(BlockModifier::Async | BlockModifier::Gen | BlockModifier::AsyncGen)
                ) =>
            {
                self.visit_new_body(expr)?
            }
            Expr::BreakExpr(e) if e.lifetime().is_none() => {
                expr.accept_children_mut(self)?;
                let label = self.label_if(|frame| frame.match_depth + frame.block_depth > 0);
                if let Expr::BreakExpr(e) = expr {
                    e.as_mut().lifetime = label;
                }
            }
            Expr::ContinueExpr(e) if e.lifetime().is_none() => {
                e.as_mut().lifetime = self.label_if(|frame| frame.block_depth > 0);
            }
            _ => expr.accept_children_mut(self)?,
        }
        ControlFlow::Continue(())
    }
}

impl LabelBreaksImpl {
    /// The label of the innermost loop, if it is needed there.
    fn label_if(&mut self, is_needed: impl FnOnce(&LoopFrame) -> bool) -> Option<Lifetime> {
        let frame = self.loops.last_mut().filter(|frame| is_needed(frame))?;
        let generated = &mut self.generated;
        let label = frame.label.get_or_insert_with(|| {
            frame.generated = true;
            *generated += 1;
            syntax::ast::make::lifetime(&format!("'r2cs_loop_{}", *generated - 1))
        });
        Some(label.clone())
    }

    fn visit_new_body(&mut self, expr: &mut Expr) -> ControlFlow<Infallible> {
        let loops = take(&mut self.loops);
        expr.accept_children_mut(self)?;
        self.loops = loops;
        ControlFlow::Continue(())
    }
}
