use super::*;

use super::children::ChildrenContainer;
use super::eir_macros::LowerCast;
use syntax::ast;

def_eir!(
    pub enum Expr {
        #[manual_construct]
        #[common_info_ast_ty = NoNode]
        RawCodeExpr {
            code: output::Code,
            divergent: bool,
        },
        #[manual_construct]
        #[common_info_ast_ty = ast::ArrayExpr]
        ArrayRepeatExpr {
            initializer: Expr,
            repeat: Expr,
        },
        #[manual_construct]
        #[common_info_ast_ty = ast::ArrayExpr]
        ArrayElementListExpr {
            elements: ChildrenContainer<Expr>,
        },
        // AsmExpr not supported
        #[common_info_ast_ty = ast::Expr]
        AwaitExpr {
            expr: Expr,
        },
        // BecomeExpr not supported
        #[common_info_ast_ty = ast::Expr]
        BinExpr {
            lhs: Expr,
            rhs: Expr,
            op_kind: BinaryOp,
        },
        #[manual_construct]
        BlockExpr {
            modifier: Option<BlockModifier>,
            statements: ChildrenContainer<Stmt>,
            tail_expr: Option<Expr>,
        },
        BreakExpr {
            expr: Option<Expr>,
            lifetime: Option<Lifetime>,
        },
        #[common_info_ast_ty = ast::Expr]
        CallExpr {
            expr: Expr,
            arg_list: ArgList,
        },
        CastExpr {
            expr: Expr,
            ty: ast::Type,
        },
        ClosureExpr {
            async_token: bool,
            param_list: ParamList,
            body: Expr,
        },
        ContinueExpr {
            lifetime: Option<Lifetime>,
        },
        FieldExpr {
            expr: Expr,
            name_ref: NameRef,
        },
        ForExpr {
            pat: Pat,
            iterable: Expr,
            label: Option<Label>,
            loop_body: BlockExpr,
        },
        // FormatArgsExpr : we process at macro level
        IfExpr {
            condition: Expr,
            then_branch: BlockExpr,
            else_branch: Option<ElseBranch>,
        },
        // IncludeBytesExpr: not supported; process at macro
        IndexExpr {
            base: Expr,
            index: Expr,
        },
        // Used in if let.
        LetExpr {
            pat: Pat,
            expr: Expr,
        },
        Literal {
            kind: LiteralKind,
        },
        LoopExpr {
            label: Option<Label>,
            loop_body: BlockExpr,
        },
        // MacroExpr: expanded
        MatchExpr {
            expr: Expr,
            match_arm_list: MatchArmList,
        },
        // OffsetOfExpr: we do in macro level
        // ParenExpr: lowered
        PathExpr {
            // empty body; resolve is important
            path: Path,
        },
        PrefixExpr {
            op_kind: UnaryOp,
            expr: Expr,
        },
        RangeExpr {
            start: Option<Expr>,
            end: Option<Expr>,
            op_kind: RangeOp,
        },
        RecordExpr {
            // path: resolve is important
            record_expr_field_list: RecordExprFieldList,
        },
        RefExpr {
            expr: Expr,
        },
        ReturnExpr {
            expr: Option<Expr>,
        },
        TryExpr {
            expr: Expr,
        },
        TupleExpr {
            fields: ChildrenContainer<Expr>,
        },
        UnderscoreExpr {
            // there is zero body for this expr
        },
        WhileExpr {
            label: Option<Label>,
            condition: Expr,
            loop_body: BlockExpr,
        },
        // YeetExpr: not stable
        // YieldExpr: not stable

        // macro expanded exprs
        #[manual_construct]
        #[common_info_ast_ty = ast::MacroExpr]
        FormatArgsExpr {
            segments: ChildrenContainer<FormatArgsSegment>,
            // Emitted as a bare interpolated string `$"..."` instead of `Format($"...")`, for a
            // parameter of an interpolated string handler type (the message of `Logging.debug`).
            handler: bool,
        },
        // panic!, unreachable! and the failure of assert!: `throw new PanicException(message)`
        #[manual_construct]
        #[common_info_ast_ty = ast::MacroExpr]
        PanicExpr {
            message: Expr,
            kind: PanicKind,
        },
        // `try { block } catch (E pat) { handler }`: the value of the block, whose calls throw an
        // error of the type of the synthetic info `error`, or of the handler (see
        // `transformer::results`). A statement form, as `if`. The node has the type information of
        // the value.
        #[manual_construct]
        #[common_info_ast_ty = NoNode]
        TryCatchExpr {
            try_block: BlockExpr,
            error: SyntheticId,
            pat: Pat,
            handler: BlockExpr,
        },
        // A `Result` value or a task of one, to or from the form that throws (see
        // `transformer::results`)
        #[manual_construct]
        #[common_info_ast_ty = NoNode]
        ResultConvExpr {
            kind: ResultConv,
            // the `Result`
            result: SyntheticId,
            expr: Expr,
        },
        // `pin!(expr)`: moves `expr` into a temporary pinned in place, emitted as `expr`. The node
        // has the type information of the macro call (`Pin<&mut T>`). For drop, the temporary
        // is dropped at the end of the statement (see `transformer::drop_scopes`).
        #[manual_construct]
        #[common_info_ast_ty = ast::MacroExpr]
        PinExpr {
            expr: Expr,
        },
        // Drop (see `transformer::drop_scopes`)
        // `scope.Track(expr)`: the temporary is disposed at the end of its statement. The node
        // has the type information of `expr`.
        #[manual_construct]
        #[common_info_ast_ty = NoNode]
        DropTrackExpr {
            scope: DropDecl,
            expr: Expr,
        },
        // `scope.CloseScope(expr)`: disposes the temporaries of the scope right after `expr`
        // (an `if` / `while` condition, a block tail, a returned value). The node has the type
        // information of `expr`.
        #[manual_construct]
        #[common_info_ast_ty = NoNode]
        DropCloseExpr {
            scope: DropDecl,
            expr: Expr,
        },
        // `d_x.Move(x)`: moves the binding out of its drop guard. The node has the type
        // information of `expr`, a path of the binding.
        #[manual_construct]
        #[common_info_ast_ty = NoNode]
        DropMoveExpr {
            expr: Expr,
        },
        // A statement that declares or ends a disposal.
        #[manual_construct]
        #[common_info_ast_ty = NoNode]
        DropDeclExpr {
            decl: DropDecl,
        },
        #[manual_construct]
        #[common_info_ast_ty = ast::MacroExpr]
        VecRepeatExpr {
            initializer: Expr,
            repeat: Expr,
        },
        #[manual_construct]
        #[common_info_ast_ty = ast::MacroExpr]
        VecListExpr {
            elements: ChildrenContainer<Expr>,
        },
        #[manual_construct]
        #[common_info_ast_ty = ast::MacroExpr]
        // similar to block, but does not introduce scope.
        // This only be valid for ExprStmt or tail_expr(s)
        MacroStmts {
            statements: ChildrenContainer<Stmt>,
            tail_expr: Option<Expr>,
        },
    }

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Eir {
        match self {
            ast::Expr::ParenExpr(paren) => ctx.lower(paren.expr().unwrap()),
            /*ast::Expr::BinExpr(bin) => From::from(new_eir_node!(BinExpr {
                lhs: ctx.lower(bin.lhs()).lower_cast("lhs"),
                rhs: ctx.lower(bin.rhs()).lower_cast("rhs"),
                op_details: LowerCast::<(_, _)>::lower_cast(bin.op_details(), "op_details").1,
                node_info: ExprInfo::Ast(bin),
            })),*/
            ast::Expr::MethodCallExpr(method_call) => From::from(new_eir_node!(CallExpr {
                expr: From::from(new_eir_node!(PathExpr {
                    path: Path::MethodCall(method_call.clone()),
                    node_info: NodeInfo::None,
                })),
                arg_list: new_eir_node!(ArgList {
                    args: From::from(
                        [method_call.receiver().unwrap()]
                            .into_iter()
                            .chain(method_call.arg_list().unwrap().args())
                            .map(|x| ctx.lower(x))
                            .collect::<Vec<_>>()
                    ),
                    node_info: NodeInfo::None,
                }),
                node_info: NodeInfo::Ast(method_call.into()),
            })),
            /*
             */
            ast::Expr::MacroExpr(macro_expr) => ctx.emit_expr_macro(macro_expr),
            ast::Expr::ArrayExpr(array) => match array.kind() {
                ArrayExprKind::Repeat {
                    initializer,
                    repeat,
                } => From::from(new_eir_node!(ArrayRepeatExpr {
                    initializer: ctx.lower(initializer).lower_cast("initializer"),
                    repeat: ctx.lower(repeat).lower_cast("repeat"),
                    node_info: NodeInfo::Ast(array),
                })),
                ArrayExprKind::ElementList(elements) => {
                    From::from(new_eir_node!(ArrayElementListExpr {
                        elements: ctx.lower(elements),
                        node_info: NodeInfo::Ast(array),
                    }))
                }
            },
            ast::Expr::BlockExpr(block) => From::from(ctx.lower(block)),
            test => panic!("{:?}", test),
        }
    }
);

impl LowerToEir for ast::BlockExpr {
    type Eir = BlockExpr;

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> BlockExpr {
        let (krate, db) = (ctx.eir_sem.krate, ctx.eir_sem.db);
        let enabled = |node: &syntax::SyntaxNode| super::cfg_enabled_node(node, krate, db);
        let stmt_list = self.stmt_list().unwrap();
        let all_statements = stmt_list.statements().count();
        let mut statements = (stmt_list.statements())
            .filter(|stmt| enabled(syntax::AstNode::syntax(stmt)))
            .collect::<Vec<_>>();
        let original_tail = stmt_list.tail_expr();
        let mut tail_expr = original_tail.clone().filter(|tail| enabled(syntax::AstNode::syntax(tail)));
        let removed = statements.len() != all_statements || original_tail.is_some() != tail_expr.is_some();
        // `{ #[cfg(a)] { x } #[cfg(b)] { y } }`: without the tail, the last expression statement
        // without `;` is the tail, as rust-analyzer lowers it
        if removed
            && tail_expr.is_none()
            && let Some(ast::Stmt::ExprStmt(last)) = statements.last()
            && last.semicolon_token().is_none()
        {
            tail_expr = last.expr();
            statements.pop();
        }
        new_eir_node!(BlockExpr {
            modifier: ctx.lower(self.modifier()),
            statements: statements.into_iter().map(|stmt| ctx.lower(stmt)).collect(),
            tail_expr: ctx.lower(tail_expr),
            node_info: NodeInfo::Ast(self),
        })
    }
}

#[derive(Clone)]
pub enum BlockModifier {
    Async,
    Unsafe,
    /*Try*/
    Const,
    AsyncGen,
    Gen,
    Label(Label),
}

impl LowerToEir for ast::BlockModifier {
    type Eir = BlockModifier;
    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Self::Eir {
        match self {
            ast::BlockModifier::Async(_) => BlockModifier::Async,
            ast::BlockModifier::Unsafe(_) => BlockModifier::Unsafe,
            ast::BlockModifier::Try { .. } => panic!("try blocks"),
            ast::BlockModifier::Const(_) => BlockModifier::Const,
            ast::BlockModifier::AsyncGen(_) => BlockModifier::AsyncGen,
            ast::BlockModifier::Gen(_) => BlockModifier::Gen,
            ast::BlockModifier::Label(label) => BlockModifier::Label(ctx.lower(label)),
        }
    }
}

def_eir!(
    pub enum ElseBranch {
        Block(BlockExpr),
        IfExpr,
    }

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Eir {
        match self {}
    }
);

def_eir!(
    pub struct MatchArmList {
        arms: ChildrenContainer<MatchArm>,
    }
);

def_eir!(
    pub struct ArgList {
        args: ChildrenContainer<Expr>,
    }
);

def_eir!(
    pub struct MatchArm {
        pat: Pat,
        guard: Option<Expr>,
        expr: Expr,
    }
);

impl LowerToEir for ast::MatchGuard {
    type Eir = Expr;

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Expr {
        ctx.lower(self.condition().unwrap())
    }
}

def_eir!(
    pub struct RecordExprFieldList {
        fields: ChildrenContainer<RecordExprField>,
        spread: Option<Expr>,
    }
);

def_eir!(
    pub struct RecordExprField {
        field_name: Option<NameRef>,
        expr: Expr,
    }
);

def_eir!(
    pub struct ParamList {
        self_param: Option<SelfParam>,
        params: ChildrenContainer<Param>,
    }
);

def_eir!(
    pub struct SelfParam {}
);

def_eir!(
    #[manual_construct]
    pub struct Param {
        pat: Pat,
        with_ty: bool,
        // ty: Option<Ty>, // resolution is important
    }
);

impl LowerToEir for ast::Param {
    type Eir = Param;

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Self::Eir {
        new_eir_node!(Param {
            pat: LowerCast::lower_cast(self.pat().lower_to_eir(ctx), "pat"),
            with_ty: self.ty().is_some(),
            node_info: CommonInfoFrom::common_info_from(self),
        })
    }
}

def_eir!(
    pub enum Stmt {
        ExprStmt,
        LetStmt,
        #[manual_construct]
        Item,
        #[manual_construct]
        Static,
    }

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Eir {
        match self {
            ast::Stmt::Item(item) => Stmt::from(item),
        }
    }
);

def_eir!(
    pub struct ExprStmt {
        expr: Expr,
    }
);

def_eir!(
    pub struct LetStmt {
        pat: Pat,
        // ty: Type, // no type, use analyzed
        initializer: Option<Expr>,
        let_else: Option<LetElse>,
    }
);

def_eir!(
    pub struct LetElse {
        block_expr: BlockExpr,
    }
);

def_eir!(
    #[common_info_ast_ty = NoNode]
    #[manual_construct]
    pub struct Static {
        name: Name,
        ty: ast::Type,
        body: Expr,
        place: syntax::SyntaxNode,
    }
);

impl std::fmt::Debug for Static {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Static")
            .field("name", &self.name().text())
            .finish_non_exhaustive()
    }
}

/// What [`PanicExpr`] throws.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PanicKind {
    /// The panic of the message.
    Message,
    /// The message is the error of a `Result`: `throw` of it (see `transformer::results`).
    Thrown,
    /// The message is the error of a `Result`: the panic of `Result::unwrap`.
    Unwrap,
}

/// The conversion of [`ResultConvExpr`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ResultConv {
    /// The `T` of a `Result<T, E>` value, or throws its error.
    Unwrap,
    /// The task of `Result<T, E>` of a task of `T` that throws.
    CatchTask,
    /// The task of `T` that throws, of a task of `Result<T, E>`.
    UnwrapTask,
    /// The `Option` of parsing the string as the unsigned integer of the `Result`, without the
    /// exception of its error.
    ParseUnsigned,
    /// `.ok()` of a call of a function of `r2cs_ok_variant`.
    OkVariant,
}

/// A disposal declared by [`DropDeclExpr`].
#[derive(Clone)]
pub enum DropDecl {
    /// `using var d_x = x;`: the binding is disposed at the end of the scope.
    Using(IdentPat),
    /// `using var d_x = DropGuard.Of(x);`: the binding is disposed at the end of the scope
    /// unless moved by [`DropMoveExpr`].
    Guard(IdentPat),
    /// `using var d_tmp_N = new DropScope();`: the scope of the temporaries of a statement.
    Scope(usize),
    /// `d_tmp_N.Dispose();`: the end of the statement of the scope.
    ScopeEnd(usize),
    /// The scope of a temporary that is not supported: the error id, written to fail the build.
    Unsupported(&'static str),
}

impl DropDecl {
    /// The C# name of the scope of temporaries.
    pub fn scope_name(index: usize) -> String {
        format!("d_tmp_{index}")
    }
}

#[derive(Clone)]
pub enum FormatArgsSegment {
    Literal(String),
    Braces(char),
    Expr(Expr),
}

impl<'a> eir_macros::EirAccessType<'a> for FormatArgsSegment {
    type Result = &'a FormatArgsSegment;

    fn cast(&'a self) -> Self::Result {
        self
    }

    fn accept_mut<V: ?Sized + MutatingEirVisitor>(
        &mut self,
        visitor: &mut V,
    ) -> ControlFlow<V::Break> {
        match self {
            FormatArgsSegment::Literal(_) => ControlFlow::Continue(()),
            FormatArgsSegment::Braces(_) => ControlFlow::Continue(()),
            FormatArgsSegment::Expr(expr) => visitor.visit_expr(expr),
        }
    }
}

def_eir!(
    pub enum Pat {
        // BoxPat // nightly
        // ConstBlockPat // nightly
        // DerefPat // nightly
        IdentPat {
            name: ast::Name,
            pat: Option<Pat>,
        },
        LiteralPat {
            literal: Literal,
        },
        // MacroPat {} // lowered
        // NotNull // nightly
        OrPat {
            pats: ChildrenContainer<Pat>,
        },
        // ParenPat // lowered
        PathPat {
            path: Path,
        },
        RangePat {
            start: Option<Pat>,
            end: Option<Pat>,
            op_kind: RangeOp,
        },
        RecordPat {
            path: Path,
            record_pat_field_list: RecordPatFieldList,
        },
        RefPat {
            pat: Pat,
            mut_token: bool,
        },
        RestPat {},
        SlicePat {
            components: SlicePatComponents,
        },
        TuplePat {
            fields: ChildrenContainer<Pat>,
        },
        TupleStructPat {
            path: Path,
            fields: ChildrenContainer<Pat>,
        },
        WildcardPat {},
    }

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Eir {
        match self {
            ast::Pat::MacroPat(macro_pat) => ctx.expand_pat_macro(macro_pat),
            ast::Pat::ParenPat(paren) => ctx.lower(paren.pat().unwrap()),
            test => panic!("unsupported: {:?}", test),
        }
    }
);

def_eir!(
    #[manual_construct]
    pub struct RecordPatFieldList {
        fields: ChildrenContainer<RecordPatField>,
        rest: bool,
    }
);
impl LowerToEir for ast::RecordPatFieldList {
    type Eir = RecordPatFieldList;

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> RecordPatFieldList {
        new_eir_node!(RecordPatFieldList {
            fields: ctx.lower(self.fields()),
            rest: self.rest_pat().is_some(),
            node_info: NodeInfo::Ast(self),
        })
    }
}

def_eir!(
    #[common_info_ast_ty = NoNode]
    #[manual_construct]
    pub struct SlicePatComponents {
        prefix: ChildrenContainer<Pat>,
        slice: Option<Pat>,
        suffix: ChildrenContainer<Pat>,
    }
);

impl LowerToEir for ast::SlicePatComponents {
    type Eir = SlicePatComponents;

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> SlicePatComponents {
        new_eir_node!(SlicePatComponents {
            prefix: ctx.lower(self.prefix.clone()).into(),
            slice: ctx.lower(self.slice.clone()),
            suffix: ctx.lower(self.suffix.clone()).into(),
            node_info: NodeInfo::None,
        })
    }
}

def_eir!(
    pub struct RecordPatField {
        field_name: NameOrNameRef,
        pat: Pat,
    }
);

// Path, and NameRef are a special node might have special meaning
#[derive(Clone)]
pub enum Path {
    Ast(ast::Path),
    MethodCall(ast::MethodCallExpr),
    IdentPat(ast::IdentPat),
    BuiltinItem(BuiltinItem),
    /// A path made without AST path: resolved when made, and the resolution is in the synthetic
    /// table of `EirSemantics`.
    Synthetic(SyntheticId),
}

impl LowerToEir for ast::Path {
    type Eir = Path;

    fn lower_to_eir(self, _: &LowerToEirCtx) -> Path {
        Path::Ast(self)
    }
}

impl EirNode for Path {
    type AstNode = AnySyntax;

    fn node_info(&self) -> NodeInfo<Self::AstNode> {
        match self {
            Path::Ast(ast) => NodeInfo::Ast(AnySyntax(syntax::AstNode::syntax(ast).clone())),
            Path::MethodCall(ast) => NodeInfo::Ast(AnySyntax(syntax::AstNode::syntax(ast).clone())),
            Path::IdentPat(ident) => {
                NodeInfo::Ast(AnySyntax(syntax::AstNode::syntax(ident).clone()))
            }
            Path::BuiltinItem(_) => NodeInfo::None,
            Path::Synthetic(id) => NodeInfo::Synthetic(*id),
        }
    }

    fn accept_children_mut<V: ?Sized + MutatingEirVisitor>(
        &mut self,
        _: &mut V,
    ) -> ControlFlow<V::Break> {
        ControlFlow::Continue(())
    }
}

#[derive(Clone)]
pub enum BuiltinItem {
    DisplayStr,
    DebugStr,
}

#[derive(Clone)]
pub enum NameRef {
    Ast(ast::NameRef),
}

impl LowerToEir for ast::NameRef {
    type Eir = NameRef;

    fn lower_to_eir(self, _: &LowerToEirCtx) -> NameRef {
        NameRef::Ast(self)
    }
}

impl NameRef {
    pub fn text(&self) -> &str {
        match self {
            NameRef::Ast(ast) => ast.text(),
        }
    }
}

impl EirNode for NameRef {
    type AstNode = ast::NameRef;

    fn node_info(&self) -> NodeInfo<Self::AstNode> {
        match self {
            NameRef::Ast(ast) => NodeInfo::Ast(ast.clone()),
        }
    }

    fn accept_children_mut<V: ?Sized + MutatingEirVisitor>(
        &mut self,
        _: &mut V,
    ) -> ControlFlow<V::Break> {
        ControlFlow::Continue(())
    }
}

def_eir!(
    pub enum NameOrNameRef {
        Name,
        NameRef,
    }

    fn lower_to_eir(self, ctx: &LowerToEirCtx) -> Eir {
        match self {}
    }
);

// Container of Expr
def_eir!(
    pub struct Fn {
        param_list: ParamList,
        body: Option<BlockExpr>,
    }
);
