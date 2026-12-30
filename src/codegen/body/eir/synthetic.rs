//! Builders of synthetic EIR nodes.
//!
//! A synthetic node has no AST node. Its semantic information (type, path resolution, binding)
//! is registered in the synthetic table of [`EirSemantics`] when the node is built, so that code
//! reading the EIR queries it the same way as AST-backed nodes.

use super::*;
use crate::codegen::body::{SyntheticInfo, SyntheticResolution};

pub struct SyntheticBuilder<'s, 'db> {
    sem: &'s EirSemantics<'db>,
    /// The syntax the built nodes come from, used for locations in diagnostics.
    origin: Option<syntax::SyntaxNode>,
}

impl<'s, 'db> SyntheticBuilder<'s, 'db> {
    pub fn new(sem: &'s EirSemantics<'db>, origin: Option<syntax::SyntaxNode>) -> Self {
        Self { sem, origin }
    }

    fn register(&self, info: SyntheticInfo<'db>) -> SyntheticId {
        self.sem.new_synthetic(SyntheticInfo {
            origin: self.origin.clone(),
            ..info
        })
    }

    fn typed(&self, ty: Option<hir::Type<'db>>) -> SyntheticId {
        self.register(SyntheticInfo {
            ty,
            ..Default::default()
        })
    }

    /// A pattern `name` that binds a new local variable of the type.
    ///
    /// The returned id identifies the binding: pass it to [`Self::binding_expr`] to refer it.
    pub fn binding_pat(&self, name: &str, ty: hir::Type<'db>) -> (Pat, SyntheticId) {
        let id = self.register(SyntheticInfo {
            ty: Some(ty),
            binding_name: Some(name.to_string()),
            ..Default::default()
        });
        let pat = Pat::IdentPat(new_eir_node!(IdentPat {
            name: syntax::ast::make::name(name),
            pat: None,
            node_info: NodeInfo::Synthetic(id),
        }));
        (pat, id)
    }

    /// An expression that refers the binding made by [`Self::binding_pat`].
    pub fn binding_expr(&self, binding: SyntheticId) -> Expr {
        let ty = self.sem.synthetic(binding).ty;
        let path = self.register(SyntheticInfo {
            resolution: Some(SyntheticResolution::Binding(binding)),
            ..Default::default()
        });
        Expr::PathExpr(new_eir_node!(PathExpr {
            path: Path::Synthetic(path),
            node_info: NodeInfo::Synthetic(self.typed(ty)),
        }))
    }

    /// An expression that refers the binding, in place of an expression of the type info: the
    /// adjustments of the expression are kept.
    pub fn binding_expr_replacing(&self, binding: SyntheticId, info: hir::TypeInfo<'db>) -> Expr {
        let path = self.register(SyntheticInfo {
            resolution: Some(SyntheticResolution::Binding(binding)),
            ..Default::default()
        });
        let expr = self.register(SyntheticInfo {
            ty: Some(info.original),
            adjusted: info.adjusted,
            ..Default::default()
        });
        Expr::PathExpr(new_eir_node!(PathExpr {
            path: Path::Synthetic(path),
            node_info: NodeInfo::Synthetic(expr),
        }))
    }

    /// A path resolved to the item, with the generic arguments if any.
    pub fn path(
        &self,
        resolution: hir::PathResolution<'db>,
        generics: Option<Vec<hir::Type<'db>>>,
    ) -> Path {
        Path::Synthetic(self.register(SyntheticInfo {
            resolution: Some(SyntheticResolution::Path(resolution, generics)),
            ..Default::default()
        }))
    }

    /// An expression of the path, such as a function or a unit variant.
    ///
    /// The type may be omitted for a callee, whose type is not used.
    pub fn path_expr(
        &self,
        resolution: hir::PathResolution<'db>,
        generics: Option<Vec<hir::Type<'db>>>,
        ty: Option<hir::Type<'db>>,
    ) -> Expr {
        Expr::PathExpr(new_eir_node!(PathExpr {
            path: self.path(resolution, generics),
            node_info: NodeInfo::Synthetic(self.typed(ty)),
        }))
    }

    /// A pattern of the path, such as a unit variant.
    pub fn path_pat(&self, resolution: hir::PathResolution<'db>, ty: hir::Type<'db>) -> Pat {
        Pat::PathPat(new_eir_node!(PathPat {
            path: self.path(resolution, None),
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// A tuple struct (or tuple variant) pattern such as `Some(pat)`.
    pub fn tuple_struct_pat(
        &self,
        resolution: hir::PathResolution<'db>,
        fields: Vec<Pat>,
        ty: hir::Type<'db>,
    ) -> Pat {
        Pat::TupleStructPat(new_eir_node!(TupleStructPat {
            path: self.path(resolution, None),
            fields: fields.into(),
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// A call expression `callee(args...)` of the type.
    pub fn call(&self, callee: Expr, args: Vec<Expr>, ty: hir::Type<'db>) -> Expr {
        Expr::CallExpr(new_eir_node!(CallExpr {
            expr: callee,
            arg_list: new_eir_node!(ArgList {
                args: args.into(),
                node_info: NodeInfo::None,
            }),
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// An expression `expr?` of the type (of the value).
    pub fn try_expr(&self, expr: Expr, ty: hir::Type<'db>) -> Expr {
        Expr::TryExpr(new_eir_node!(TryExpr {
            expr,
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// The value `()`.
    pub fn unit_expr(&self, unit: hir::Type<'db>) -> Expr {
        Expr::TupleExpr(new_eir_node!(TupleExpr {
            fields: vec![].into(),
            node_info: NodeInfo::Synthetic(self.typed(Some(unit))),
        }))
    }

    /// `throw` of the error of the type. The node has the type information of the error.
    pub fn throw_expr(&self, error: Expr, ty: hir::Type<'db>) -> Expr {
        Expr::PanicExpr(new_eir_node!(PanicExpr {
            message: error,
            kind: PanicKind::Thrown,
            node_info: self.info(ty),
        }))
    }

    /// The panic of `Result::unwrap` of the error of the type.
    pub fn unwrap_failed_expr(&self, error: Expr, ty: hir::Type<'db>) -> Expr {
        Expr::PanicExpr(new_eir_node!(PanicExpr {
            message: error,
            kind: PanicKind::Unwrap,
            node_info: self.info(ty),
        }))
    }

    /// `try { block } catch (error pat) { handler }` of the type.
    pub fn try_catch(
        &self,
        try_block: BlockExpr,
        error: hir::Type<'db>,
        pat: Pat,
        handler: BlockExpr,
        ty: hir::Type<'db>,
    ) -> Expr {
        Expr::TryCatchExpr(new_eir_node!(TryCatchExpr {
            try_block,
            error: self.typed(Some(error)),
            pat,
            handler,
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// The node info of a call of the type that throws.
    pub fn throwing_info<T>(&self, ty: hir::Type<'db>) -> NodeInfo<T> {
        NodeInfo::Synthetic(self.register(SyntheticInfo {
            ty: Some(ty),
            throws: true,
            ..Default::default()
        }))
    }

    /// The conversion of `expr`, whose `Result` is `result`, to the type.
    pub fn result_conv(&self, kind: ResultConv, result: hir::Type<'db>, expr: Expr, ty: hir::Type<'db>) -> Expr {
        Expr::ResultConvExpr(new_eir_node!(ResultConvExpr {
            kind,
            result: self.typed(Some(result)),
            expr,
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// The node info of a node of the type.
    pub fn info<T>(&self, ty: hir::Type<'db>) -> NodeInfo<T> {
        NodeInfo::Synthetic(self.typed(Some(ty)))
    }

    /// An `await` of the type.
    pub fn await_expr(&self, expr: Expr, ty: hir::Type<'db>) -> Expr {
        Expr::AwaitExpr(new_eir_node!(AwaitExpr {
            expr,
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// A `return expr` expression.
    pub fn return_expr(&self, expr: Option<Expr>) -> Expr {
        Expr::ReturnExpr(new_eir_node!(ReturnExpr {
            expr,
            node_info: NodeInfo::Synthetic(self.typed(None)),
        }))
    }

    /// A statement `let pat = init;`.
    pub fn let_stmt(&self, pat: Pat, initializer: Expr) -> Stmt {
        Stmt::LetStmt(new_eir_node!(LetStmt {
            pat,
            initializer: Some(initializer),
            let_else: None,
            node_info: NodeInfo::None,
        }))
    }

    /// A statement `let pat = init;` that evaluates an argument of a call before the call, at the
    /// start of the block that replaces the call: the temporaries in it live as they did in the
    /// call, to the end of the statement around the block, and so does the value if it is borrowed
    /// (the receiver of `open()?.read(..)`).
    pub fn early_let_stmt(&self, pat: Pat, initializer: Expr) -> Stmt {
        Stmt::LetStmt(new_eir_node!(LetStmt {
            pat,
            initializer: Some(initializer),
            let_else: None,
            node_info: NodeInfo::Synthetic(self.register(SyntheticInfo {
                early_let: true,
                ..Default::default()
            })),
        }))
    }

    /// A statement `let pat = init else { else_block };`.
    pub fn let_else_stmt(&self, pat: Pat, initializer: Expr, else_block: BlockExpr) -> Stmt {
        Stmt::LetStmt(new_eir_node!(LetStmt {
            pat,
            initializer: Some(initializer),
            let_else: Some(new_eir_node!(LetElse {
                block_expr: else_block,
                node_info: NodeInfo::None,
            })),
            node_info: NodeInfo::None,
        }))
    }

    /// A statement `expr;`.
    pub fn expr_stmt(&self, expr: Expr) -> Stmt {
        Stmt::ExprStmt(new_eir_node!(ExprStmt {
            expr,
            node_info: NodeInfo::None,
        }))
    }

    /// A block `{ statements; tail }`.
    pub fn block_expr(&self, statements: Vec<Stmt>, tail_expr: Option<Expr>) -> Expr {
        Expr::BlockExpr(self.block(statements, tail_expr))
    }

    /// A block `{ statements; tail }` of the type.
    pub fn typed_block_expr(&self, statements: Vec<Stmt>, tail_expr: Expr, ty: hir::Type<'db>) -> Expr {
        let mut block = self.block(statements, Some(tail_expr));
        block.as_mut().node_info = self.info(ty);
        Expr::BlockExpr(block)
    }

    /// A block `{ statements; tail }` as [`BlockExpr`].
    pub fn block(&self, statements: Vec<Stmt>, tail_expr: Option<Expr>) -> BlockExpr {
        new_eir_node!(BlockExpr {
            modifier: None,
            statements: statements.into(),
            tail_expr,
            node_info: NodeInfo::None,
        })
    }

    /// An unlabeled `break` expression without value.
    pub fn break_expr(&self) -> Expr {
        Expr::BreakExpr(new_eir_node!(BreakExpr {
            expr: None,
            lifetime: None,
            node_info: NodeInfo::Synthetic(self.typed(None)),
        }))
    }

    /// `break 'label value`.
    pub fn labeled_break_expr(&self, label: &Lifetime, value: Option<Expr>) -> Expr {
        Expr::BreakExpr(new_eir_node!(BreakExpr {
            expr: value,
            lifetime: Some(label.clone()),
            node_info: NodeInfo::Synthetic(self.typed(None)),
        }))
    }

    /// `'label: { statements; tail }` of the type.
    pub fn labeled_block_expr(
        &self,
        label: &Lifetime,
        statements: Vec<Stmt>,
        tail_expr: Expr,
        ty: hir::Type<'db>,
    ) -> Expr {
        let mut block = self.block(statements, Some(tail_expr));
        block.as_mut().modifier = Some(BlockModifier::Label(make_label(label)));
        block.as_mut().node_info = self.info(ty);
        Expr::BlockExpr(block)
    }

    /// A `label: loop { body }` expression of the type.
    pub fn loop_expr(
        &self,
        label: Option<Label>,
        loop_body: BlockExpr,
        ty: hir::Type<'db>,
    ) -> Expr {
        Expr::LoopExpr(new_eir_node!(LoopExpr {
            label,
            loop_body,
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// A `!expr` expression of the type.
    pub fn not_expr(&self, expr: Expr, ty: hir::Type<'db>) -> Expr {
        Expr::PrefixExpr(new_eir_node!(PrefixExpr {
            op_kind: UnaryOp::Not,
            expr,
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }

    /// An `if condition { then_branch }` expression without `else`, of the type `()`.
    pub fn if_expr(&self, condition: Expr, then_branch: BlockExpr, unit: hir::Type<'db>) -> Expr {
        Expr::IfExpr(new_eir_node!(IfExpr {
            condition,
            then_branch,
            else_branch: None,
            node_info: NodeInfo::Synthetic(self.typed(Some(unit))),
        }))
    }

    /// A match arm `pat => expr` without guard.
    pub fn match_arm(&self, pat: Pat, expr: Expr) -> MatchArm {
        new_eir_node!(MatchArm {
            pat,
            guard: None,
            expr,
            node_info: NodeInfo::None,
        })
    }

    /// A `match expr { arms... }` expression of the type.
    pub fn match_expr(&self, expr: Expr, arms: Vec<MatchArm>, ty: hir::Type<'db>) -> Expr {
        Expr::MatchExpr(new_eir_node!(MatchExpr {
            expr,
            match_arm_list: new_eir_node!(MatchArmList {
                arms: arms.into(),
                node_info: NodeInfo::None,
            }),
            node_info: NodeInfo::Synthetic(self.typed(Some(ty))),
        }))
    }
}

/// A label `'name:` not in the source.
pub fn make_label(lifetime: &Lifetime) -> Label {
    let text = format!("fn f() {{ {}: loop {{}} }}", lifetime.text());
    use syntax::AstNode;
    let parse = syntax::SourceFile::parse(&text, syntax::Edition::CURRENT);
    let label = (parse.tree().syntax().descendants())
        .find_map(Label::cast)
        .expect("label");
    Label::cast(label.syntax().clone_subtree()).unwrap()
}
