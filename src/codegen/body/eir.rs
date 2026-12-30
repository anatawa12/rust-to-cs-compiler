//! EIR: Expression IR
//!
//! Intermediate representation of expressions and statements.
//! (Since Rust block is an expression, all expressions may include statements.)
//!
//! Originally, the r2cs compiler was written in words of expression, but we have found some
//! ir transformation is hard to implement with AST because of macro boundary. Therefore, we
//! introduced the EIR.
//!
//! This EIR is similar to THIR in rustc but this is a much higher-level representation.
//! For example, EIR has while, for and loop but HIR has loop only and others are desugured.
//!
//! Most of EIR nodes are backed by AST node and holds that for accessing types of expression,
//! but non-AST-backed EIR nodes are there.

#[macro_use]
#[doc(hidden)]
pub mod eir_macros;

// needs new_eir_node
mod children;
mod macro_expansion;
mod node_info;
mod nodes;
mod synthetic;

use crate::codegen::body::EirSemantics;
use crate::codegen::output;
use ast::HasAttrs as _;
use std::fmt::Display;
use std::ops::ControlFlow;
use syntax::ast;
use syntax::ast::ArrayExprKind;
use syntax::ast::{HasArgList, HasLoopBody, HasName, RangeItem};

pub use ast::ArithOp;
pub use ast::BinaryOp;
pub use ast::CmpOp;
pub use ast::Item;
pub use ast::Label;
pub use ast::Lifetime;
pub use ast::LiteralKind;
pub use ast::LogicOp;
pub use ast::Name;
pub use ast::Ordering;
pub use ast::RangeOp;
pub use ast::UnaryOp;
pub(super) use children::ChildrenContainer;
use itertools::Either;
pub use node_info::*;
pub use nodes::*;
pub use synthetic::{SyntheticBuilder, make_label};

pub struct LowerToEirCtx<'g, 'db> {
    pub eir_sem: &'g EirSemantics<'db>,
}

impl LowerToEirCtx<'_, '_> {
    pub fn lower<T: LowerToEir>(&self, expr: T) -> T::Eir {
        LowerToEir::lower_to_eir(expr, self)
    }
}

pub trait LowerToEir {
    type Eir;
    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Self::Eir;
}

pub trait EirNode {
    type AstNode: ast::AstNode;
    fn node_info(&self) -> NodeInfo<Self::AstNode>;

    fn syntax_text(&self) -> impl Display {
        match self.node_info() {
            NodeInfo::Ast(ast) => Either::Left(ast::AstNode::syntax(&ast).text()),
            NodeInfo::Synthetic(_) => Either::Right("synthetic"),
            NodeInfo::None => Either::Right("no-syntax"),
        }
    }

    fn accept_mut<V: ?Sized + MutatingEirVisitor>(
        &mut self,
        visitor: &mut V,
    ) -> ControlFlow<V::Break> {
        self.accept_children_mut(visitor)
    }

    fn accept_children_mut<V: ?Sized + MutatingEirVisitor>(
        &mut self,
        visitor: &mut V,
    ) -> ControlFlow<V::Break>;
}

pub trait MutatingEirVisitor {
    type Break;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        f.accept_children_mut(self)
    }

    fn visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        expr.accept_children_mut(self)
    }

    fn visit_block_expr(&mut self, block: &mut BlockExpr) -> ControlFlow<Self::Break> {
        block.accept_children_mut(self)
    }

    fn visit_if_expr(&mut self, if_expr: &mut IfExpr) -> ControlFlow<Self::Break> {
        if_expr.accept_children_mut(self)
    }

    fn visit_stmt(&mut self, stmt: &mut Stmt) -> ControlFlow<Self::Break> {
        stmt.accept_children_mut(self)
    }

    fn visit_pat(&mut self, pat: &mut Pat) -> ControlFlow<Self::Break> {
        pat.accept_children_mut(self)
    }
}

#[derive(Clone)]
pub enum NoNode {}

impl ast::AstNode for NoNode {
    fn can_cast(_: syntax::SyntaxKind) -> bool
    where
        Self: Sized,
    {
        false
    }

    fn cast(_: syntax::SyntaxNode) -> Option<Self>
    where
        Self: Sized,
    {
        None
    }

    fn syntax(&self) -> &syntax::SyntaxNode {
        match *self {}
    }
}

impl From<NoNode> for ast::Expr {
    fn from(value: NoNode) -> Self {
        match value {}
    }
}

impl From<NoNode> for ast::Stmt {
    fn from(value: NoNode) -> Self {
        match value {}
    }
}

#[derive(Clone)]
pub struct AnySyntax(syntax::SyntaxNode);
impl ast::AstNode for AnySyntax {
    fn can_cast(_: syntax::SyntaxKind) -> bool
    where
        Self: Sized,
    {
        true
    }

    fn cast(syntax: syntax::SyntaxNode) -> Option<Self>
    where
        Self: Sized,
    {
        Some(AnySyntax(syntax))
    }

    fn syntax(&self) -> &syntax::SyntaxNode {
        &self.0
    }
}

impl<T: LowerToEir> LowerToEir for Option<T> {
    type Eir = Option<T::Eir>;
    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Option<T::Eir> {
        self.map(|t| t.lower_to_eir(ctx))
    }
}

impl LowerToEir for Option<syntax::SyntaxToken> {
    type Eir = bool;

    fn lower_to_eir(self, _: &LowerToEirCtx) -> bool {
        self.is_some()
    }
}

/// Whether the `#[cfg]` / `#[cfg_attr(.., cfg(..))]` of `value` are enabled in `krate`.
pub fn cfg_enabled(value: &impl HasAttrs, krate: hir::Crate, db: &dyn hir::db::HirDatabase) -> bool {
    cfg_enabled_attrs(value.attrs(), krate, db)
}

/// Whether the cfgs of the AST node are enabled. The attributes of an expression statement are
/// on its expression.
pub fn cfg_enabled_node(
    node: &syntax::SyntaxNode,
    krate: hir::Crate,
    db: &dyn hir::db::HirDatabase,
) -> bool {
    use syntax::AstNode;
    let node = match ast::ExprStmt::cast(node.clone()).and_then(|stmt| stmt.expr()) {
        Some(expr) => expr.syntax().clone(),
        None => node.clone(),
    };
    match ast::AnyHasAttrs::cast(node) {
        Some(node) => cfg_enabled_attrs(node.attrs(), krate, db),
        None => true,
    }
}

fn cfg_enabled_attrs(
    mut attrs: impl Iterator<Item = ast::Attr>,
    krate: hir::Crate,
    db: &dyn hir::db::HirDatabase,
) -> bool {
    fn check_meta(meta: ast::Meta, krate: hir::Crate, db: &dyn hir::db::HirDatabase) -> Option<bool> {
        match meta {
            ast::Meta::CfgMeta(meta) => {
                let cfg_predicate = meta.cfg_predicate()?;
                let cfg_predicate = hir::CfgExpr::parse_from_ast(cfg_predicate);
                krate.cfg(db).check(&cfg_predicate)
            }
            ast::Meta::CfgAttrMeta(meta) => {
                let cfg_predicate = meta.cfg_predicate()?;
                let cfg_predicate = hir::CfgExpr::parse_from_ast(cfg_predicate);
                if krate.cfg(db).check(&cfg_predicate)? {
                    for meta in meta.metas() {
                        if check_meta(meta, krate, db) == Some(false) {
                            return Some(false);
                        }
                    }
                    None
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    attrs.all(|attr| {
        let Some(meta) = attr.meta() else { return true };
        check_meta(meta, krate, db).unwrap_or(true)
    })
}

pub trait HasAttrs {
    fn attrs(&self) -> impl Iterator<Item = ast::Attr>;
}

impl HasAttrs for Expr {
    fn attrs(&self) -> impl Iterator<Item = ast::Attr> {
        match self.node_info() {
            NodeInfo::Ast(ast) => Some(ast.attrs()).into_iter().flatten(),
            NodeInfo::Synthetic(_) | NodeInfo::None => None.into_iter().flatten(),
        }
    }
}

impl HasAttrs for MatchArm {
    fn attrs(&self) -> impl Iterator<Item = ast::Attr> {
        match self.node_info() {
            NodeInfo::Ast(ast) => Some(ast.attrs()).into_iter().flatten(),
            NodeInfo::Synthetic(_) | NodeInfo::None => None.into_iter().flatten(),
        }
    }
}

impl HasAttrs for RecordExprField {
    fn attrs(&self) -> impl Iterator<Item = ast::Attr> {
        match self.node_info() {
            NodeInfo::Ast(ast) => Some(ast.attrs()).into_iter().flatten(),
            NodeInfo::Synthetic(_) | NodeInfo::None => None.into_iter().flatten(),
        }
    }
}

impl<Ast, Eir> LowerToEir for Vec<Ast>
where
    Ast: ast::AstNode,
    Ast: LowerToEir<Eir = Eir>,
{
    type Eir = Vec<Eir>;

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Vec<Eir> {
        self.into_iter().map(|x| ctx.lower(x)).collect()
    }
}

macro_rules! lower_identity {
    ($ty: ty) => {
        impl LowerToEir for $ty {
            type Eir = Self;

            fn lower_to_eir(self, _: &LowerToEirCtx) -> $ty {
                self
            }
        }
    };
}
macro_rules! ast_eir_node {
    ($ty: ty) => {
        lower_identity!($ty);
        impl EirNode for $ty {
            type AstNode = Self;

            fn node_info(&self) -> NodeInfo<Self::AstNode> {
                NodeInfo::Ast(self.clone())
            }

            fn accept_children_mut<V: ?Sized + MutatingEirVisitor>(
                &mut self,
                _: &mut V,
            ) -> ControlFlow<V::Break> {
                ControlFlow::Continue(())
            }
        }
    };
}

lower_identity!(UnaryOp);
lower_identity!(BinaryOp);
lower_identity!(ArithOp);
lower_identity!(LogicOp);
lower_identity!(RangeOp);
lower_identity!(BlockModifier);
lower_identity!(LiteralKind);
ast_eir_node!(Lifetime);
ast_eir_node!(Label);
ast_eir_node!(ast::Type);
ast_eir_node!(Name);
ast_eir_node!(Item);
