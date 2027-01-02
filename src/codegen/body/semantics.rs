use crate::codegen::body::eir;
use crate::codegen::body::eir::{EirNode, LowerToEir};
use crate::codegen::simple_extensions::*;
use hir::{AsAssocItem, HasSource};
use ra_internal::ImplExt as _;
use syntax::ast::HasArgList;
use hir::db::HirDatabase;
use ide_db::line_index;
use itertools::Either;
use ra_internal::LangItems;
use std::cell::RefCell;
use std::marker::PhantomData;
use syntax::ast;
use vfs::Vfs;

/// The wrapper struct of hir::Semantics, that handles eir nodes rather than ast nodes.
///
/// There are few other functions that are not avaiable in hir::Semantics, but we do use for
/// semantics analysis.
pub struct EirSemantics<'db> {
    pub db: &'db dyn HirDatabase,
    hir: hir::Semantics<'db, dyn HirDatabase>,
    vfs: &'db Vfs,
    pub lang_items: &'db LangItems,
    /// The transpiled crate, whose cfgs are checked
    pub krate: hir::Crate,
    synthetic: RefCell<Vec<SyntheticInfo<'db>>>,
}

impl<'db> EirSemantics<'db> {
    pub fn new(
        db: &'db dyn HirDatabase,
        vfs: &'db Vfs,
        lang_items: &'db LangItems,
        krate: hir::Crate,
    ) -> Self {
        Self {
            db,
            hir: hir::Semantics::new_dyn(db),
            vfs,
            lang_items,
            krate,
            synthetic: RefCell::new(Vec::new()),
        }
    }
}

/// The semantic information of a synthetic EIR node: a node made by a transformer (or by
/// lowering) that has no AST node of its own.
///
/// Queries of [`EirSemantics`] (type, path resolution, binding, location) consult this for a
/// node whose info is [`eir::NodeInfo::Synthetic`], so that code reading the EIR does not need to
/// know whether a node is synthetic.
#[derive(Clone, Default)]
pub struct SyntheticInfo<'db> {
    /// The syntax the node comes from, used for locations in diagnostics.
    pub origin: Option<syntax::SyntaxNode>,
    /// The type of the expression or the pattern.
    pub ty: Option<hir::Type<'db>>,
    /// The type after adjustments (autoref, deref etc.), if any: a synthetic node replacing an
    /// expression keeps the adjustments of the expression.
    pub adjusted: Option<hir::Type<'db>>,
    /// The resolution of the path.
    pub resolution: Option<SyntheticResolution<'db>>,
    /// The name of the binding introduced by the synthetic `IdentPat`.
    pub binding_name: Option<String>,
    /// The expression is a call (or its `await`) that throws the error of its `Result`: its type
    /// is the `Ok` one (see `transformer::results`).
    pub throws: bool,
    /// The `let` evaluates a part of the expression that its block replaces (see
    /// [`crate::codegen::body::eir::SyntheticBuilder::early_let_stmt`]).
    pub early_let: bool,
}

#[derive(Clone)]
pub enum SyntheticResolution<'db> {
    /// The path resolves to the item, with the generic arguments if any.
    Path(hir::PathResolution<'db>, Option<Vec<hir::Type<'db>>>),
    /// The path refers to the binding introduced by a synthetic `IdentPat`.
    Binding(eir::SyntheticId),
}

fn synthetic_type_info(ty: hir::Type<'_>) -> hir::TypeInfo<'_> {
    hir::TypeInfo {
        original: ty,
        adjusted: None,
    }
}

/// A local variable: the one Rust defines, or the one a transformer introduces.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Binding<'db> {
    Local(hir::Local<'db>),
    Synthetic(eir::SyntheticId),
}

impl<'db> EirSemantics<'db> {
    pub fn new_synthetic(&self, info: SyntheticInfo<'db>) -> eir::SyntheticId {
        let mut table = self.synthetic.borrow_mut();
        let id = eir::SyntheticId(u32::try_from(table.len()).unwrap());
        table.push(info);
        id
    }

    pub fn synthetic(&self, id: eir::SyntheticId) -> SyntheticInfo<'db> {
        self.synthetic.borrow()[id.0 as usize].clone()
    }

    /// The binding the pattern introduces.
    pub fn binding_of(&self, pat: &eir::IdentPat) -> Option<Binding<'db>> {
        match pat.node_info() {
            eir::NodeInfo::Ast(ast) => self.hir.to_def(&ast).map(Binding::Local),
            eir::NodeInfo::Synthetic(id) => Some(Binding::Synthetic(id)),
            eir::NodeInfo::None => None,
        }
    }

    /// The binding the path refers to, if it refers to a local variable.
    pub fn resolve_path_binding(&self, path: &eir::Path) -> Option<Binding<'db>> {
        if let eir::Path::Synthetic(id) = path
            && let Some(SyntheticResolution::Binding(binding)) = self.synthetic(*id).resolution
        {
            return Some(Binding::Synthetic(binding));
        }
        match self.resolve_path(path)? {
            hir::PathResolution::Local(local) => Some(Binding::Local(local)),
            _ => None,
        }
    }

    pub fn binding_ty(&self, binding: Binding<'db>) -> hir::Type<'db> {
        match binding {
            Binding::Local(local) => local.ty(self.db),
            Binding::Synthetic(id) => self.synthetic(id).ty.expect("synthetic binding type"),
        }
    }

    pub fn binding_name(&self, binding: Binding<'db>) -> String {
        match binding {
            Binding::Local(local) => local.name(self.db).as_str().to_string(),
            Binding::Synthetic(id) => self
                .synthetic(id)
                .binding_name
                .expect("synthetic binding name"),
        }
    }
}

/// EirSemantics Specific: We provide a way to show location of several nodes, including ast nodes.
impl<'db> EirSemantics<'db> {
    /// The syntax of the items of the module, from the tree of these semantics (for locations):
    /// the file of a file module, the inline module (`mod m { .. }`), or none for a block.
    pub fn module_items_root(&self, module: hir::Module) -> Option<syntax::SyntaxNode> {
        use syntax::AstNode;
        let source = module.definition_source(self.db);
        let root = self.hir.parse_or_expand(source.file_id);
        match source.value {
            hir::ModuleSource::SourceFile(_) => Some(root),
            hir::ModuleSource::Module(m) => {
                let range = m.syntax().text_range();
                (root.descendants())
                    .find(|n| n.text_range() == range && syntax::ast::Module::can_cast(n.kind()))
            }
            hir::ModuleSource::BlockExpr(_) => None,
        }
    }

    /// The crate of the code of the node.
    pub fn krate_of(&self, node: &syntax::SyntaxNode) -> Option<hir::Crate> {
        self.hir.scope(node).map(|scope| scope.krate())
    }

    /// The location of the declaration of the field.
    pub fn location_of_field(&self, field: hir::Field) -> String {
        match self.hir.source(field).map(|s| (s.file_id, s.value)) {
            Some((_, hir::FieldSource::Named(field))) => self.location(&field),
            Some((_, hir::FieldSource::Pos(field))) => self.location(&field),
            None => "unknown location".to_string(),
        }
    }

    pub fn location<M>(&self, node: &impl NodeWithLocation<M>) -> String {
        if let Some(loc) = node.text_range(self) {
            let loc = self.hir.diagnostics_display_range_for_range(loc);

            let path = self.vfs.file_path(loc.file_id);
            let line_index = line_index(self.db, loc.file_id);
            let line_col = line_index.line_col(loc.range.start());

            format!("{}:{}:{}", path, line_col.line + 1, line_col.col + 1)
        } else {
            "unknown location".to_string()
        }
    }
}

pub trait NodeWithLocation<M> {
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>>;
}

// blanket impl for ref wrapping
pub struct NodeWithLocationRef<T>(PhantomData<T>);
impl<T: NodeWithLocation<M>, M> NodeWithLocation<NodeWithLocationRef<M>> for &T {
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        (**self).text_range(sem)
    }
}

pub struct NodeWithLocationAstNode;
impl<T: syntax::AstNode> NodeWithLocation<NodeWithLocationAstNode> for T {
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        Some(hir::InFile::new(
            sem.hir.hir_file_for(self.syntax()),
            self.syntax().text_range(),
        ))
    }
}

impl NodeWithLocation<syntax::SyntaxNode> for syntax::SyntaxNode {
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        Some(hir::InFile::new(
            sem.hir.hir_file_for(self),
            self.text_range(),
        ))
    }
}

impl NodeWithLocation<syntax::SyntaxToken> for syntax::SyntaxToken {
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        Some(hir::InFile::new(
            sem.hir.hir_file_for(&self.parent()?),
            self.text_range(),
        ))
    }
}

impl NodeWithLocation<hir::InFile<syntax::TextRange>> for hir::InFile<syntax::TextRange> {
    fn text_range(&self, _: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        Some(*self)
    }
}

pub struct NodeWithLocationNodeOrToken<T>(PhantomData<T>);
impl<Ast: syntax::AstNode> NodeWithLocation<NodeWithLocationNodeOrToken<Ast>>
    for syntax::NodeOrToken<Ast, syntax::SyntaxToken>
{
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        match self {
            syntax::NodeOrToken::Node(node) => node.text_range(sem),
            syntax::NodeOrToken::Token(token) => NodeWithLocation::text_range(token, sem),
        }
    }
}

fn node_info_text_range<T: syntax::AstNode>(
    info: eir::NodeInfo<T>,
    sem: &EirSemantics,
) -> Option<hir::InFile<syntax::TextRange>> {
    match info {
        eir::NodeInfo::Ast(ast) => ast.text_range(sem),
        eir::NodeInfo::Synthetic(id) => {
            NodeWithLocation::text_range(&sem.synthetic(id).origin?, sem)
        }
        eir::NodeInfo::None => None,
    }
}

pub struct NodeWithLocationEirExpr;
impl<T: Clone + Into<eir::Expr>> NodeWithLocation<NodeWithLocationEirExpr> for T {
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        node_info_text_range(self.clone().into().node_info(), sem)
    }
}

pub struct NodeWithLocationEirPat;
impl<T: Clone + Into<eir::Pat>> NodeWithLocation<NodeWithLocationEirPat> for T {
    fn text_range(&self, sem: &EirSemantics) -> Option<hir::InFile<syntax::TextRange>> {
        node_info_text_range(self.clone().into().node_info(), sem)
    }
}

impl<'db> EirSemantics<'db> {
    #[track_caller]
    pub fn type_of_expr(&self, expr: &eir::Expr) -> hir::TypeInfo<'db> {
        self.type_of_expr_impl(expr).unwrap()
    }

    #[track_caller]
    pub fn type_of_expr_opt(&self, expr: &eir::Expr) -> Option<hir::TypeInfo<'db>> {
        self.type_of_expr_impl(expr).ok()
    }

    #[track_caller]
    fn type_of_expr_impl(&self, expr: &eir::Expr) -> Result<hir::TypeInfo<'db>, String> {
        match expr.node_info() {
            eir::NodeInfo::Ast(expr) => self
                .hir
                .type_of_expr(&expr)
                .ok_or_else(|| format!("unknown type expr at {}", self.location(&expr))),
            eir::NodeInfo::Synthetic(id) => {
                let info = self.synthetic(id);
                (info.ty)
                    .map(|original| hir::TypeInfo {
                        original,
                        adjusted: info.adjusted,
                    })
                    .ok_or_else(|| "no type for synthetic expr".to_string())
            }
            eir::NodeInfo::None => Err("no type for expr info".to_string()),
        }
    }

    /// Whether the index expression is a place that is written to, which rust-analyzer resolves
    /// to `IndexMut::index_mut` (`a[i] = v`, `&mut a[i]`).
    pub fn is_index_mut(&self, index_expr: &eir::IndexExpr) -> bool {
        let eir::NodeInfo::Ast(ast) = index_expr.node_info() else {
            return false;
        };
        let Some(function) = self.hir.resolve_index_expr(&ast) else {
            return false;
        };
        // the method of the trait, or that of the impl for a known type
        let trait_ = match function.as_assoc_item(self.db).map(|x| x.container(self.db)) {
            Some(hir::AssocItemContainer::Trait(trait_)) => Some(trait_),
            Some(hir::AssocItemContainer::Impl(impl_)) => impl_.trait_(self.db),
            None => None,
        };
        trait_.is_some() && trait_ == self.lang_items.IndexMut()
    }

    pub fn is_divergent(&self, expr: &eir::Expr) -> bool {
        if let eir::Expr::RawCodeExpr(raw) = expr
            && raw.divergent()
        {
            true
        } else if let eir::Expr::PanicExpr(_) = expr {
            true
        } else {
            self.type_of_expr_opt(expr)
                .is_some_and(|x| x.original().is_never())
        }
    }

    pub fn resolve_path_with_subst(
        &self,
        path: &eir::Path,
    ) -> Option<(hir::PathResolution<'db>, Option<Vec<hir::Type<'db>>>)> {
        let generics = |subst: Option<hir::GenericSubstitution<'db>>| {
            subst.map(|subst| subst.all_types(self.db))
        };
        match path {
            eir::Path::Ast(ast) => {
                let (resolution, subst) = self.hir.resolve_path_with_subst(ast)?;
                Some((resolution, generics(subst)))
            }
            eir::Path::MethodCall(ast) => match self.hir.resolve_method_call_fallback(ast) {
                Some((Either::Left(f), sub)) => {
                    let generics = match sub {
                        Some(sub) => Some(sub.all_types(self.db)),
                        None => self.derive_method_call_generics(f, ast),
                    };
                    Some((hir::PathResolution::Def(hir::ModuleDef::Function(f)), generics))
                }
                _ => None,
            },
            eir::Path::Synthetic(id) => match self.synthetic(*id).resolution? {
                SyntheticResolution::Path(resolution, generics) => Some((resolution, generics)),
                SyntheticResolution::Binding(_) => None,
            },
            eir::Path::IdentPat(ident) => {
                Some((hir::PathResolution::Local(self.hir.to_def(ident)?), None))
            }
            eir::Path::BuiltinItem(_) => None,
        }
    }

    /// The type arguments of a call of a method of a builtin derive impl, for which
    /// rust-analyzer gives no substitution: those of the type (the parameters of the impl are
    /// those of the type), then those of the method, from the types of the arguments of the
    /// parameters typed by them (`H` of `Hash::hash<H>(&self, state: &mut H)`).
    fn derive_method_call_generics(
        &self,
        f: hir::Function,
        call: &ast::MethodCallExpr,
    ) -> Option<Vec<hir::Type<'db>>> {
        let db = self.db;
        let hir::AssocItemContainer::Impl(impl_) = f.as_assoc_item(db)?.container(db) else {
            return None;
        };
        if !impl_.is_builtin_derive() {
            return None;
        }
        let strip = |mut ty: hir::Type<'db>| {
            while let Some((inner, _)) = ty.as_reference() {
                ty = inner;
            }
            ty
        };
        let receiver = strip(self.hir.type_of_expr(&call.receiver()?)?.original);
        let mut generics = receiver.type_arguments().collect::<Vec<_>>();
        let impl_params =
            crate::codegen::ty::generic_types(&hir::GenericDef::from(impl_).params0(db)).count();
        if impl_params != generics.len() {
            return None;
        }
        let params = f.params_without_self(db);
        let args = call.arg_list()?.args().collect::<Vec<_>>();
        for param in crate::codegen::ty::generic_types(&hir::GenericDef::from(f).params0(db)) {
            let param_ty = param.ty(db);
            let (_, arg) = (params.iter().zip(&args))
                .find(|(p, _)| strip(p.ty().clone()) == param_ty)?;
            generics.push(strip(self.hir.type_of_expr(arg)?.original));
        }
        Some(generics)
    }

    /// Resolves the name as written in the scope, like a single-segment path.
    pub fn resolve_name_in_scope(
        &self,
        scope: &syntax::SyntaxNode,
        name: &str,
    ) -> Option<hir::PathResolution<'db>> {
        let mut resolved = None;
        self.hir
            .scope(scope)?
            .process_all_names(&mut |cur_name, def| {
                if cur_name.as_str() == name {
                    resolved.get_or_insert(def);
                }
            });
        match resolved? {
            hir::ScopeDef::ModuleDef(r) => Some(hir::PathResolution::Def(r)),
            hir::ScopeDef::GenericParam(_) => None,
            hir::ScopeDef::ImplSelfType(r) => Some(hir::PathResolution::SelfType(r)),
            hir::ScopeDef::AdtSelfType(r) => Some(hir::PathResolution::Def(r.into())),
            hir::ScopeDef::Local(r) => Some(hir::PathResolution::Local(r)),
            hir::ScopeDef::Label(_) => None,
            hir::ScopeDef::Unknown => None,
        }
    }

    pub fn resolve_path(&self, path: &eir::Path) -> Option<hir::PathResolution<'db>> {
        self.resolve_path_with_subst(path).map(|(r, _)| r)
    }

    /// `resolve_path` for the path of a pattern: `Self` (`let Self { a, b } = self;`) is the
    /// struct of the impl.
    pub fn resolve_pattern_path(&self, path: &eir::Path) -> Option<hir::PathResolution<'db>> {
        match self.resolve_path(path)? {
            hir::PathResolution::SelfType(impl_) => match impl_.self_ty(self.db).as_adt() {
                Some(adt) => Some(hir::PathResolution::Def(hir::ModuleDef::Adt(adt))),
                None => Some(hir::PathResolution::SelfType(impl_)),
            },
            resolved => Some(resolved),
        }
    }

    pub fn type_of_pat(&self, pat: &eir::Pat) -> Option<hir::TypeInfo<'db>> {
        match pat.node_info() {
            eir::NodeInfo::Ast(ast) => self.hir.type_of_pat(&ast),
            eir::NodeInfo::Synthetic(id) => self.synthetic(id).ty.map(synthetic_type_info),
            eir::NodeInfo::None => None,
        }
    }

    /// `ref` / `ref mut` (explicit, or by match ergonomics) or move.
    pub fn binding_mode_of(&self, pat: &eir::IdentPat) -> Option<hir::BindingMode> {
        match pat.node_info() {
            eir::NodeInfo::Ast(ast) => self.hir.binding_mode_of_pat(&ast),
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => None,
        }
    }

    pub fn resolve_field(
        &self,
        field_expr: &eir::FieldExpr,
    ) -> Option<Either<hir::Field, hir::TupleField<'db>>> {
        match field_expr.node_info() {
            eir::NodeInfo::Ast(ast) => self.hir.resolve_field(&ast),
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => None,
        }
    }

    /// Whether the block is in the expansion of a derive.
    pub fn is_in_derive(&self, block: &eir::BlockExpr) -> bool {
        match block.node_info() {
            eir::NodeInfo::Ast(ast) => {
                let file = self.hir.hir_file_for(syntax::AstNode::syntax(&ast));
                ra_internal::is_derive_macro_file(self.db, file)
            }
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => false,
        }
    }

    pub fn resolve_variant(&self, record_expr: &eir::RecordExpr) -> Option<hir::Variant> {
        match record_expr.node_info() {
            eir::NodeInfo::Ast(ast) => self.hir.resolve_variant(ast.clone()),
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => None,
        }
    }

    pub fn resolve_bind_pat_to_const(&self, pat: &eir::IdentPat) -> Option<hir::ModuleDef> {
        match pat.node_info() {
            eir::NodeInfo::Ast(ast) => self.hir.resolve_bind_pat_to_const(&ast),
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => None,
        }
    }

    pub fn resolve_type(&self, ty: &ast::Type) -> Option<hir::Type<'db>> {
        self.hir.resolve_type(ty)
    }

    pub fn module_of_block(&self, block: &ast::BlockExpr) -> hir::Module {
        self.hir
            .scope(syntax::AstNode::syntax(block))
            .unwrap()
            .module()
    }
}

impl<'db> EirSemantics<'db> {
    pub fn source<Def: HasSource>(&self, def: Def) -> Option<hir::InFile<Def::Ast>> {
        self.hir.source(def)
    }

    pub fn lower<A: LowerToEir>(&self, def: A) -> A::Eir {
        let lowerer = eir::LowerToEirCtx { eir_sem: self };
        lowerer.lower(def)
    }

    pub fn eir_node<Def: HasEir>(&self, def: Def) -> Option<Def::Eir> {
        def.to_eir(self)
    }

    pub fn resolve_macro_call(&self, macro_call: &ast::MacroCall) -> Option<hir::Macro> {
        self.hir.resolve_macro_call(macro_call)
    }

    pub fn expand_macro_call(
        &self,
        macro_call: &ast::MacroCall,
    ) -> Option<hir::InFile<syntax::SyntaxNode>> {
        self.hir.expand_macro_call(macro_call)
    }

    pub fn descend_into_macros(
        &self,
        token: syntax::SyntaxToken,
    ) -> smallvec::SmallVec<[syntax::SyntaxToken; 1]> {
        self.hir.descend_into_macros(token)
    }
}

impl<'db> EirSemantics<'db> {
    pub fn to_def<T: ToDef>(&self, eir: &T) -> Option<T::Result<'db>> {
        eir.to_def_impl(self)
    }
}

pub trait ToDef {
    type Result<'db>;
    fn to_def_impl<'db>(&self, sem: &EirSemantics<'db>) -> Option<Self::Result<'db>>;
}

macro_rules! to_def_hir {
    ($ty: ty => $def: ty) => {
        impl ToDef for $ty {
            type Result<'db> = $def;

            fn to_def_impl<'db>(&self, sem: &EirSemantics<'db>) -> Option<Self::Result<'db>> {
                sem.hir.to_def(self)
            }
        }
    };
}
to_def_hir!(ast::IdentPat => hir::Local<'db>);
to_def_hir!(ast::Fn => hir::Function);
to_def_hir!(ast::Enum => hir::Enum);
to_def_hir!(ast::Struct => hir::Struct);
to_def_hir!(ast::Impl => hir::Impl);
to_def_hir!(ast::Const => hir::Const);
to_def_hir!(ast::Static => hir::Static);
to_def_hir!(ast::Trait => hir::Trait);

impl ToDef for eir::IdentPat {
    type Result<'db> = hir::Local<'db>;

    fn to_def_impl<'db>(&self, sem: &EirSemantics<'db>) -> Option<Self::Result<'db>> {
        match &self.node_info() {
            eir::NodeInfo::Ast(ast) => sem.hir.to_def(ast),
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => None,
        }
    }
}

impl ToDef for eir::SelfParam {
    type Result<'db> = hir::Local<'db>;

    fn to_def_impl<'db>(&self, sem: &EirSemantics<'db>) -> Option<Self::Result<'db>> {
        match &self.node_info() {
            eir::NodeInfo::Ast(ast) => sem.hir.to_def(ast),
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => None,
        }
    }
}

impl ToDef for eir::Fn {
    type Result<'db> = hir::Function;

    fn to_def_impl<'db>(&self, sem: &EirSemantics<'db>) -> Option<Self::Result<'db>> {
        match &self.node_info() {
            eir::NodeInfo::Ast(ast) => sem.hir.to_def(ast),
            eir::NodeInfo::Synthetic(_) | eir::NodeInfo::None => None,
        }
    }
}

pub trait HasEir {
    type Eir;

    fn to_eir<'db>(&self, sem: &EirSemantics<'db>) -> Option<Self::Eir>;
}

impl HasEir for hir::Function {
    type Eir = eir::Fn;

    fn to_eir<'db>(&self, sem: &EirSemantics<'db>) -> Option<Self::Eir> {
        Some(sem.lower(sem.hir.source(*self)?.value))
    }
}
