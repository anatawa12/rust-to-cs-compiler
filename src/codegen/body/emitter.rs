//! Generates C# expressions and statements from Rust HIR bodies.

use crate::codegen::errors::CsError;
use crate::codegen::witness::WitnessGoal;
use super::super::{CodeGenerator, generic_args, names, output::Code};
use crate::codegen::body::eir;
use crate::codegen::body::eir::EirNode;
use crate::codegen::body::transformer::implicit_returns;
use crate::codegen::body::semantics::{Binding, EirSemantics};
use crate::codegen::constructable::{Constructable, ConstructableDef};
use crate::codegen::decl::CsFunctionType;
use crate::codegen::diagnostics;
use crate::codegen::function_resolution::{ArgSource, ResolvedFunction};
use crate::codegen::simple_extensions::*;
use crate::codegen::str_offsets;
use crate::codegen::subslices;
use crate::codegen::ty::CsTypeOption;
use eir::{ArithOp, BinaryOp, LogicOp, RangeOp, UnaryOp};
use hir::db::HirDatabase;
use hir::{HasCrate, ModuleDef, PathResolution, StructKind, Type, sym};
use itertools::Either;
use ra_internal::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use std::sync::atomic::AtomicUsize;
use syntax::ast;

mod derive;
mod drop;
mod numeric;
mod strings;
mod value_semantics;

/// `s` escaped for a C# string (or char) literal. Rust's `escape_default` writes `\u{3042}`, which
/// is not C#. Non-ASCII characters are escaped to keep the output ASCII.
pub(crate) fn escape_cs(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            ' '..='~' => out.push(c),
            c if (c as u32) <= 0xFFFF => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => write!(out, "\\U{:08x}", c as u32).unwrap(),
        }
    }
    out
}

/// Generates C# for the body of a single function.
pub struct EirEmitter<'g, 'db> {
    cg: &'g CodeGenerator<'db>,
    /// Mapping from a binding to the C# local name allocated for it.
    locals: RefCell<HashMap<Binding<'db>, String>>,
    /// Counter per original Rust name for uniqueness.
    name_counts: RefCell<HashMap<String, usize>>,
    cs_type: CsFunctionType,
    ctx: RefCell<CodeContext<'db>>,
    /// The function being emitted is the `bool F(.., out T)` of `r2cs_try_pattern`.
    pub try_pattern: bool,
    /// The C# type of the `Option` of the `m_Ok..` being emitted (`r2cs_ok_variant`): a `return`
    /// makes `Some`, and a `throw` of the error is `None`.
    pub ok_variant_option: Option<String>,

    // internals
    match_index: AtomicUsize,
    /// The labels of the blocks being emitted: a `break` to them has the assignment of the value.
    block_labels: RefCell<Vec<String>>,

    pub deferred: RefCell<Vec<ItemInBody>>,
}

/// Items emitting are deferred.
/// Caller must generate those items.
#[derive(Debug, Clone)]
pub enum ItemInBody {
    Function(hir::Function),
    Adt(hir::Adt),
    Const(hir::Const),
    Impl(hir::Impl),
    Static(hir::Static),
    Trait(hir::Trait),
    EirStatic(EirStatic),
}

#[derive(Debug, Clone)]
pub struct EirStatic {
    pub node: std::sync::Arc<eir::Static>,
    pub module: hir::Module,
}

impl_from!(hir::Function, hir::Adt(hir::Enum, hir::Struct), hir::Impl, hir::Const, hir::Static, hir::Trait, EirStatic for ItemInBody);

impl hir::HasContainer for ItemInBody {
    fn container(&self, db: &dyn HirDatabase) -> hir::ItemContainer {
        match self {
            ItemInBody::Function(i) => hir::HasContainer::container(i, db),
            ItemInBody::Const(i) => hir::HasContainer::container(i, db),
            ItemInBody::Adt(hir::Adt::Struct(i)) => hir::HasContainer::container(i, db),
            ItemInBody::Adt(hir::Adt::Enum(i)) => hir::HasContainer::container(i, db),
            ItemInBody::Adt(hir::Adt::Union(i)) => hir::HasContainer::container(i, db),
            ItemInBody::Static(i) => hir::HasContainer::container(i, db),
            ItemInBody::Trait(i) => hir::HasContainer::container(i, db),
            ItemInBody::Impl(i) => hir::ItemContainer::Module(i.module(db)),
            ItemInBody::EirStatic(s) => hir::ItemContainer::Module(s.module),
        }
    }
}

impl<'g, 'db> std::ops::Deref for EirEmitter<'g, 'db> {
    type Target = CodeGenerator<'db>;

    fn deref(&self) -> &Self::Target {
        self.cg
    }
}

struct CodeContext<'db> {
    is_async: bool,
    returning: hir::Type<'db>,
    /// Whether a `return` in expression position is emitted as `throw Returns<R>(..)`, which the
    /// body has to catch (async bodies don't: `RustTask` takes it as the result).
    returns_by_exception: bool,
    /// Whether the body, not async, returns the `()` as a value (see `returns_unit_value`).
    returns_unit_value: bool,
    /// Whether a `return` returns from a function of `r2cs_try_pattern` (not from a closure in it).
    try_pattern: bool,
}

impl<'g, 'db> EirEmitter<'g, 'db> {
    pub fn new(cg: &'g CodeGenerator<'db>, is_async: bool, cs_type: CsFunctionType) -> Self {
        Self {
            cg,
            locals: RefCell::new(HashMap::new()),
            name_counts: RefCell::new(HashMap::new()),
            ctx: RefCell::new(CodeContext {
                is_async,
                returning: hir::Type::error(cg.db, cg.krate),
                returns_by_exception: false,
                returns_unit_value: false,
                            try_pattern: false,
            }),
            match_index: AtomicUsize::new(0),
            block_labels: Default::default(),
            deferred: RefCell::new(Vec::new()),
            cs_type,
            try_pattern: false,
            ok_variant_option: None,
        }
    }

    pub fn deferred(&mut self) -> &mut Vec<ItemInBody> {
        self.deferred.get_mut()
    }

    /// Emit the full function body block.
    pub fn emit_function_body(&self, mut f: eir::Fn, out: &mut Code) {
        if let Some(marker) = crate::codegen::body::immutable_moves::check(self.cg, &mut f) {
            out.wln(format!("{marker}();"));
        }
        crate::codegen::body::transformer::transform(self.cg, &mut f);
        self.emit_function_body_impl(f, out)
    }

    pub fn emit_expr(&self, mut expr: eir::Expr) -> Code {
        crate::codegen::body::immutable_moves::check(self.cg, &mut expr);
        crate::codegen::body::transformer::transform(self.cg, &mut expr);
        self.emit_expr_str_ast(&expr)
    }

    /// Emits the expression as statements, for the items in it (collected in `deferred`).
    pub fn emit_expr_as_stmt(&self, out: &mut Code, mut expr: eir::Expr) {
        crate::codegen::body::immutable_moves::check(self.cg, &mut expr);
        crate::codegen::body::transformer::transform(self.cg, &mut expr);
        self.emit_expr_as_stmt_ast(out, &expr, ExprGenOption::default());
    }
}

impl<'g, 'db> EirEmitter<'g, 'db> {
    /// Whether the expression (references removed) is of a type parameter or its associated
    /// type, whose comparison cannot be written with C# operators.
    /// The witness of `PartialEq` / `PartialOrd` for a comparison, or `None` for a comparison of
    /// C# primitives (numbers, `bool` and `char`) by the C# operator. The references on both sides
    /// are removed: the impls for references compare their referents, and C# has the values.
    fn cmp_witness(&self, lhs: &eir::Expr, rhs: &eir::Expr, cmp: eir::CmpOp) -> Option<WitnessGoal<'db>> {
        let mut lhs = self.eir_sem.type_of_expr(lhs).original;
        let mut rhs = self.eir_sem.type_of_expr(rhs).original;
        while let (Some((l, _)), Some((r, _))) = (lhs.as_reference(), rhs.as_reference()) {
            (lhs, rhs) = (l, r);
        }
        let ordering = matches!(cmp, eir::CmpOp::Ord { .. });
        // `str`, `String`, `Box<str>` ..: the C# string
        if !ordering && self.is_cs_string(&lhs) && self.is_cs_string(&rhs) {
            return None;
        }
        // the C# types of i128 and u128 do not have the operators, and C# bool and Rune do not
        // have `<`
        let is_primitive = |ty: &hir::Type<'db>| {
            ty.as_builtin().is_some_and(|b| {
                !(b.is_str()
                    || matches!(b.name().as_str(), "i128" | "u128")
                    || ordering && (b.is_bool() || b.is_char()))
            })
        };
        if is_primitive(&lhs) && is_primitive(&rhs) {
            return None;
        }
        let lang_items = self.cg.lang_items;
        let trait_ = match cmp {
            eir::CmpOp::Eq { .. } => lang_items.PartialEq(),
            eir::CmpOp::Ord { .. } => lang_items.PartialOrd(),
        }
        .expect("lang item of the comparison");
        Some(WitnessGoal::new(trait_, vec![lhs, rhs]))
    }

    /// The witness of `Index` for `base[index]`, or `None` for the indexing built into the
    /// transpiler (`is_builtin_index_type`), converted to the hand-written `.Index(i)`.
    fn index_witness(&self, base: &eir::Expr, index: &eir::Expr, mutable: bool) -> Option<WitnessGoal<'db>> {
        let base_ty = self.eir_sem.type_of_expr(base);
        let mut base_ty = base_ty.adjusted.unwrap_or(base_ty.original);
        if self.cg.is_builtin_index_type(&base_ty) {
            return None;
        }
        while let Some((inner, _)) = base_ty.as_reference() {
            base_ty = inner;
        }
        let index_ty = self.eir_sem.type_of_expr(index).original;
        let index_trait = if mutable { self.cg.lang_items.IndexMut()? } else { self.cg.lang_items.Index()? };
        Some(WitnessGoal::new(index_trait, vec![base_ty, index_ty]))
    }

    fn alloc_binding(&self, binding: Binding<'db>) -> String {
        let rust_name = self.eir_sem.binding_name(binding);
        let mut name_counts = self.name_counts.borrow_mut();
        let count = name_counts.entry(rust_name.clone()).or_insert(0);
        let cs_name = names::local_name(&rust_name, *count);
        *count += 1;
        self.add_local(binding, cs_name.clone());
        cs_name
    }

    fn binding_name(&self, binding: Binding<'db>) -> String {
        if let Some(name) = self.locals.borrow().get(&binding) {
            return name.clone();
        }

        if let Binding::Local(local) = binding
            && let Either::Left(pat) = local.primary_source(self.db).source.value
            && let Some(new_local) = self.eir_sem.to_def(&pat)
            && local != new_local
        {
            self.binding_name(Binding::Local(new_local))
        } else {
            let id = "r2cs_unsupported_unbound_binding";
            diagnostics::error(id, format!("no C# variable for {binding:?}"), "<unknown>");
            id.to_string()
        }
    }

    fn label_name(&self, l: &eir::Lifetime) -> String {
        names::camel(&l.text()[1..]) + "_l"
    }

    fn add_local(&self, binding: Binding<'db>, name: String) {
        self.locals.borrow_mut().insert(binding, name);
    }

    /// Reports code that cannot be converted (see `diagnostics`), and returns the id to write at
    /// its place so that the C# build fails there.
    fn unsupported(&self, id: &'static str, message: impl std::fmt::Display, location: impl std::fmt::Display) -> Code {
        diagnostics::error(id, message, location);
        id.into()
    }

    fn add_deferred(&self, deferred: impl Into<ItemInBody>) {
        self.deferred.borrow_mut().push(deferred.into());
    }

    /// The unnamed consts that macros (`#[derive(Serialize)]`) expanded in the block module of an
    /// item in the body: they are not statements of the body (`const _: () = { impl .. };`).
    fn add_deferred_derive_consts(&self, module: hir::Module) {
        for decl in module.declarations(self.db) {
            if let hir::ModuleDef::Const(c) = decl
                && c.name(self.db).is_none()
                && hir::HasSource::source(c, self.db).is_some_and(|src| src.file_id.is_macro())
                && !(self.deferred.borrow().iter())
                    .any(|item| matches!(item, &ItemInBody::Const(x) if x == c))
            {
                self.add_deferred(c);
            }
        }
    }

    fn inc_match_index(&self) -> usize {
        self.match_index
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn check_cfg(&self, value: &impl eir::HasAttrs) -> bool {
        eir::cfg_enabled(value, self.krate, self.db)
    }

    fn is_async(&self) -> bool {
        self.ctx.borrow().is_async
    }

    fn returning_type(&self) -> hir::Type<'db> {
        self.ctx.borrow().returning.clone()
    }

    /// The type argument of `ReturnException` for the current body.
    fn return_exception_type_cs(&self) -> String {
        let returning = self.returning_type();
        if returning.is_unit() {
            "global::System.ValueTuple".into()
        } else {
            self.rust_type_to_cs(&returning)
        }
    }

    /// Wraps the statements of the current body with `try`/`catch` for `return` in expression
    /// position, if any. Async bodies are not wrapped: `RustTask` takes the exception as the
    /// result.
    fn catch_returns_by_exception(&self, body: Code) -> Code {
        if !self.ctx.borrow().returns_by_exception || self.is_async() {
            return body;
        }
        let return_stmt = if self.returning_type().is_unit() && !self.ctx.borrow().returns_unit_value {
            "return;\n"
        } else {
            "return r2cs_return.Value;\n"
        };
        code!(
            "try {\n",
            indent,
            body,
            dedent,
            "} catch (r2CsRuntime.ReturnException<",
            self.return_exception_type_cs(),
            "> r2cs_return) {\n",
            indent,
            return_stmt,
            dedent,
            "}\n"
        )
    }

    fn new_ctx(&self, new: CodeContext<'db>) -> impl Drop {
        struct RestoreCtxScope<'a, 'db> {
            cell: &'a RefCell<CodeContext<'db>>,
            prev: Option<CodeContext<'db>>,
        }

        impl Drop for RestoreCtxScope<'_, '_> {
            fn drop(&mut self) {
                *self.cell.borrow_mut() = self.prev.take().unwrap();
            }
        }

        let mut ctx = self.ctx.borrow_mut();
        let prev = std::mem::replace(&mut *ctx, new);
        RestoreCtxScope {
            cell: &self.ctx,
            prev: Some(prev),
        }
    }

    #[tracing::instrument(skip_all)]
    fn emit_function_body_impl(&self, f: eir::Fn, out: &mut Code) {
        let params = f.param_list();
        let f_def = self.eir_sem.to_def(&f).unwrap();
        let returns_unit_value = self.cg.returns_unit_value(f_def);
        let _scope = self.new_ctx(CodeContext {
            is_async: self.is_async(),
            returning: match returns_unit_value {
                true => hir::Type::new_tuple(self.db, &[]),
                false => self.cg.emitted_ret_ty(f_def),
            },
            returns_by_exception: false,
            returns_unit_value,
            try_pattern: self.try_pattern,
        });
        if let Some(self_param) = params.self_param() {
            match self.cs_type {
                CsFunctionType::TraitDefaultImpl
                | CsFunctionType::Witness
                | CsFunctionType::Extension => {
                    self.add_local(
                        Binding::Local(self.eir_sem.to_def(self_param).unwrap()),
                        "self".into(),
                    );
                }
                _ => {
                    self.add_local(
                        Binding::Local(self.eir_sem.to_def(self_param).unwrap()),
                        "this".into(),
                    );
                }
            }
        }
        for param in params.params() {
            match param.pat() {
                eir::Pat::IdentPat(ident) if let Some(binding) = self.eir_sem.binding_of(ident) => {
                    self.alloc_binding(binding);
                }
                // binds nothing (`_`, `()`)
                eir::Pat::WildcardPat(_) => {}
                eir::Pat::TuplePat(tuple) if tuple.fields().next().is_none() => {}
                _ => {
                    let id = "r2cs_unsupported_parameter_pattern";
                    diagnostics::error(
                        id,
                        "a function parameter other than a binding",
                        self.eir_sem.location(param.pat()),
                    );
                    // the uses of the bindings in it are the same error, not unbound bindings
                    for binding in self.collect_bindings_in_pat_ast(param.pat()) {
                        self.add_local(binding, id.to_string());
                    }
                    out.wln(format!("{id};"));
                }
            }
        }
        if let Some(body) = f.body() {
            let mut body_code = Code::new();
            self.emit_returning_block(&mut body_code, body);
            out.w(self.catch_returns_by_exception(body_code));
        } else {
            // e.g. a builtin derive that emitter/derive.rs does not implement
            let id = self.unsupported(
                "r2cs_unsupported_function_without_body",
                format!("`{}` has no body to convert", f_def.name(self.db).as_str()),
                "<unknown>",
            );
            out.wln(code!(id, ";"));
        }
    }
}

#[derive(Clone)]
struct ExprGenOption {}

impl ExprGenOption {
    fn default() -> Self {
        Self {}
    }

    fn non_last(&self) -> ExprGenOption {
        Self {}
    }
}

#[derive(Copy, Clone, Debug)]
struct EmittedExprInfo {
    diverging: bool,
}

impl EmittedExprInfo {
    pub fn diverging() -> Self {
        Self { diverging: true }
    }

    pub fn non_diverging() -> Self {
        Self { diverging: false }
    }
}

impl BitOr<EmittedExprInfo> for EmittedExprInfo {
    type Output = EmittedExprInfo;
    fn bitor(self, rhs: EmittedExprInfo) -> Self::Output {
        Self {
            diverging: self.diverging | rhs.diverging,
        }
    }
}

impl BitAnd<EmittedExprInfo> for EmittedExprInfo {
    type Output = EmittedExprInfo;
    fn bitand(self, rhs: EmittedExprInfo) -> Self::Output {
        Self {
            diverging: self.diverging & rhs.diverging,
        }
    }
}

impl BitAndAssign for EmittedExprInfo {
    fn bitand_assign(&mut self, rhs: Self) {
        *self = *self & rhs
    }
}

impl BitOrAssign<EmittedExprInfo> for EmittedExprInfo {
    fn bitor_assign(&mut self, rhs: EmittedExprInfo) {
        *self = *self | rhs
    }
}

impl<'g, 'db> EirEmitter<'g, 'db> {
    /// Emit an expression as a statement (with semicolon if needed).
    fn emit_expr_as_stmt_ast(
        &self,
        out: &mut Code,
        expr: &eir::Expr,
        option: ExprGenOption,
    ) -> EmittedExprInfo {
        if !self.check_cfg(expr) {
            return EmittedExprInfo::non_diverging();
        }

        match expr {
            eir::Expr::BlockExpr(block_expr) if block_expr.modifier().is_none() => {
                let statements = block_expr.statements();
                let tail = block_expr.tail_expr();
                // the `using`s of the drops end with the block
                let has_drops = block_expr.statements().any(|stmt| {
                    matches!(stmt, eir::Stmt::ExprStmt(e) if matches!(e.expr(), eir::Expr::DropDeclExpr(_)))
                });
                if has_drops {
                    out.wln("{");
                    out.indent();
                }
                let info = self.emit_block_contents(out, statements, tail, option);
                if has_drops {
                    out.dedent();
                    out.wln("}");
                }
                info
            }
            eir::Expr::BlockExpr(block_expr)
                if let Some(eir::BlockModifier::Label(label)) = block_expr.modifier() =>
            {
                let name = self.label_name(&label.lifetime().unwrap());
                let can_break = implicit_returns::block_can_break(block_expr, &label);
                self.block_labels.borrow_mut().push(name.clone());
                // not a `goto`, which cannot jump over a `using` declaration even out of its block
                out.wln(if can_break { format!("{name}: do {{") } else { "{".to_string() });
                out.indent();
                let info = self.emit_simple_block_as_stmt(out, block_expr, option);
                out.dedent();
                self.block_labels.borrow_mut().pop();
                if can_break {
                    out.wln("} while (false);");
                    return EmittedExprInfo::non_diverging();
                }
                out.wln("}");
                info
            }
            eir::Expr::PanicExpr(panic)
                if panic.kind() == eir::PanicKind::Thrown
                    && let Some(option) = &self.ok_variant_option =>
            {
                out.w("return ").w(option.as_str()).wln(".None;");
                EmittedExprInfo::diverging()
            }
            eir::Expr::ReturnExpr(ret_expr) => {
                // a unit value (`i.hash(h)` of a match arm at the tail) is a statement: the C#
                // function returns void
                if let Some(value_expr) = ret_expr.expr()
                    && self.eir_sem.type_of_expr_opt(value_expr).is_some_and(|x| x.original.is_unit())
                {
                    let info = self.emit_expr_as_stmt_ast(out, value_expr, ExprGenOption::default());
                    if !info.diverging {
                        self.emit_return_void(out);
                    }
                    EmittedExprInfo::diverging()
                } else if let Some(value_expr) = ret_expr.expr()
                    && let Some(option) = &self.ok_variant_option
                {
                    let value = self.emit_adjusted(
                        self.emit_expr_str_ast(value_expr),
                        self.eir_sem.type_of_expr(value_expr),
                        || "return".to_string(),
                    );
                    out.w("return ").w(option.as_str()).w(".Some(").w(value).wln(");");
                    EmittedExprInfo::diverging()
                } else if let Some(value_expr) = ret_expr.expr()
                    && self.ctx.borrow().try_pattern
                {
                    self.emit_try_pattern_return(out, value_expr);
                    EmittedExprInfo::diverging()
                } else if let Some(value_expr) = ret_expr.expr() {
                    out.w("return ")
                        .w(self.emit_adjusted(
                            self.emit_expr_str_ast(value_expr),
                            self.eir_sem.type_of_expr(value_expr),
                            || "return".to_string(),
                        ))
                        .wln(";");
                    EmittedExprInfo::diverging()
                } else {
                    self.emit_return_void(out);
                    EmittedExprInfo::diverging()
                }
            }
            eir::Expr::TupleExpr(tuple_expr) if tuple_expr.fields().next().is_none() => {
                out.wln("/* () unit expr */;");
                EmittedExprInfo::non_diverging()
            }
            eir::Expr::IfExpr(if_expr) => {
                let condition = if_expr.condition();
                let then_branch = if_expr.then_branch();
                let else_branch = if_expr.else_branch();

                let cond = self.emit_expr_str_ast(condition);
                out.w("if (").w(cond).wln(") {");
                out.indent();
                let then_part = self.emit_simple_block_as_stmt(out, then_branch, option.clone());
                out.dedent();
                let else_part = match else_branch {
                    Some(eir::ElseBranch::IfExpr(else_if)) => {
                        out.w("} else ");
                        // TODO: prevent cloning
                        self.emit_expr_as_stmt_ast(out, &else_if.clone().into(), option.clone())
                    }
                    Some(eir::ElseBranch::Block(else_e)) => {
                        out.w("} else {");
                        out.wln("");
                        out.indent();
                        let part = self.emit_simple_block_as_stmt(out, else_e, option.clone());
                        out.dedent();
                        out.wln("}");
                        part
                    }
                    None => {
                        out.wln("}");
                        EmittedExprInfo::non_diverging()
                    }
                };

                then_part & else_part
            }
            eir::Expr::TryCatchExpr(try_catch) => {
                self.emit_try_catch(out, try_catch, |out, block| {
                    self.emit_simple_block_as_stmt(out, block, option.clone())
                })
            }
            eir::Expr::LoopExpr(loop_expr) => {
                let label = loop_expr.label();
                let body = loop_expr.loop_body();

                let label_str = label
                    .map(|l| format!("{}: ", self.label_name(&l.lifetime().unwrap())))
                    .unwrap_or_default();
                out.w(label_str).wln("while (true) {");
                out.indent();
                self.emit_simple_block_as_stmt(out, body, option.non_last());
                out.dedent();
                out.wln("}");
                // a loop with `break` has a type other than `!`, but not after its `break`s with
                // a value are made `return`s
                let diverging = (self.eir_sem.type_of_expr_opt(expr))
                    .is_none_or(|info| info.original.is_never())
                    || !implicit_returns::loop_can_break(loop_expr);
                if diverging {
                    EmittedExprInfo::diverging()
                } else {
                    EmittedExprInfo::non_diverging()
                }
            }
            eir::Expr::WhileExpr(while_expr) => {
                let label = while_expr.label();
                let condition = while_expr.condition();
                let body = while_expr.loop_body();

                let label_str = label
                    .map(|l| format!("{}: ", self.label_name(&l.lifetime().unwrap())))
                    .unwrap_or_default();
                out.w(label_str)
                    .w("while (")
                    .w(self.emit_expr_str_ast(condition))
                    .wln(") {");
                out.indent();
                self.emit_simple_block_as_stmt(out, body, option.non_last());
                out.dedent();
                out.wln("}");

                EmittedExprInfo::non_diverging()
            }
            eir::Expr::ForExpr(for_expr) => {
                let label = for_expr.label();
                let pat = for_expr.pat();
                let iterable = for_expr.iterable();
                let body = for_expr.loop_body();

                let label_str = label
                    .map(|l| format!("{}: ", self.label_name(&l.lifetime().unwrap())))
                    .unwrap_or_default();
                let temp_name = format!("__temp_{}", self.inc_match_index());
                let mut iterable_cs = self.emit_expr_str_ast(iterable);
                // `for x in &mut iter`: `foreach` disposes the enumerator, which ends the iterator
                // that is still used after the loop (left with `return` in serde's `FlatMapAccess`)
                if let Some(ty) = self.eir_sem.type_of_expr_opt(iterable)
                    && let Some((inner, hir::Mutability::Mut)) = ty.adjusted().as_reference()
                    && (self.lang_items.Iterator())
                        .is_some_and(|iterator| inner.impls_trait(self.db, iterator, &[]))
                {
                    iterable_cs = code!("IterHelper.Borrowed(", iterable_cs, ")");
                } else if let Some(ty) = self.eir_sem.type_of_expr_opt(iterable)
                    && let Some((inner, mutability)) = ty.adjusted().as_reference()
                    && inner.as_adt().is_some()
                    && (self.lang_items.IntoIterator())
                        .is_some_and(|into_iterator| inner.impls_trait(self.db, into_iterator, &[]))
                {
                    // `for x in &v` where `v` has its own `IntoIterator`: the C# `GetEnumerator`
                    // of the class is the by-value `into_iter`, which may consume it (see
                    // `ref_into_iter_method`)
                    let method = match mutability {
                        hir::Mutability::Shared => "m_Iter",
                        hir::Mutability::Mut => "m_IterMut",
                    };
                    iterable_cs = code!("(", iterable_cs, ").", method, "()");
                }
                out.w(label_str)
                    .w("foreach (var ")
                    .w(&temp_name)
                    .w(" in ")
                    .w(iterable_cs)
                    .wln(") {");
                out.indent();
                self.emit_let_stmt(out, pat, code!(&temp_name), Self::emit_unreachable);
                self.emit_simple_block_as_stmt(out, body, option.non_last());
                out.dedent();
                out.wln("}");

                EmittedExprInfo::non_diverging()
            }
            eir::Expr::MatchExpr(match_expr)
                if let Some(result) = self.emit_unwrap_match(out, match_expr, option.clone()) =>
            {
                result
            }
            eir::Expr::MatchExpr(match_expr) => {
                let arms = match_expr.match_arm_list();
                let match_expr = match_expr.expr();
                let scrutinee = self.emit_expr_str_ast(match_expr);
                out.w("switch (").w(scrutinee).wln(") {");
                out.indent();

                let mut result = EmittedExprInfo::diverging();
                for arm in arms.arms().filter(|arm| self.check_cfg(*arm)) {
                    // Emit pattern check
                    let pat_cs = self.emit_pattern_ast(arm.pat());

                    out.w("case ").w(pat_cs).w(" ");
                    if let Some(guard) = arm.guard() {
                        out.w("when ");
                        out.w(self.emit_expr_str_ast(guard));
                    }
                    out.wln(":{");
                    out.indent();
                    // the arm has braces already
                    let arm_res = match arm.expr() {
                        eir::Expr::BlockExpr(block) if block.modifier().is_none() => {
                            self.emit_simple_block_as_stmt(out, block, option.clone())
                        }
                        arm_expr => self.emit_expr_as_stmt_ast(out, arm_expr, option.clone()),
                    };
                    if !arm_res.diverging {
                        out.wln("break;");
                    }
                    result &= arm_res;
                    out.dedent();
                    out.wln("}");
                }
                // a match is exhaustive in Rust, so no arm matches only null (an enum value is
                // never null in the generated code): `throw null!` throws NullReferenceException,
                // in 2 bytes of IL instead of 6 for `throw new NullReferenceException()`
                out.wln("default: throw null!;");
                out.dedent();

                out.wln("}");
                result
            }
            eir::Expr::BreakExpr(break_expr) => {
                let label = break_expr.lifetime();
                let break_expr = break_expr.expr();

                if let Some(label) = label.map(|label| self.label_name(label))
                    && self.block_labels.borrow().contains(&label)
                {
                    // the value is an assignment, or `()`
                    let info = match break_expr {
                        Some(value) => self.emit_expr_as_stmt_ast(out, value, option.non_last()),
                        None => EmittedExprInfo::non_diverging(),
                    };
                    if !info.diverging {
                        out.wln(format!("break {label};"));
                    }
                    return EmittedExprInfo::diverging();
                }

                if let Some(e) = break_expr {
                    let id = self.unsupported(
                        "r2cs_unsupported_break_with_value",
                        "a break with a value here",
                        self.eir_sem.location(expr),
                    );
                    out.wln(code!(id, "(", self.emit_expr_str_ast(e), ");"));
                    EmittedExprInfo::diverging()
                } else {
                    if let Some(label) = label {
                        // C# 15 labeled break
                        out.wln(format!("break {};", self.label_name(label)));
                        EmittedExprInfo::diverging()
                    } else {
                        out.wln("break;");
                        EmittedExprInfo::diverging()
                    }
                }
            }
            eir::Expr::ContinueExpr(continue_expr) => {
                let label = continue_expr.lifetime();
                let label_str = if let Some(label) = label {
                    // C# 15 labeled continue
                    format!(" {}", self.label_name(label))
                } else {
                    String::new()
                };
                out.wln(format!("continue{};", label_str));
                EmittedExprInfo::diverging()
            }

            eir::Expr::MacroStmts(stmts) => {
                self.emit_block_contents(out, stmts.statements(), stmts.tail_expr(), option)
            }
            eir::Expr::PanicExpr(_) => {
                let s = self.emit_expr_str_ast_inner(expr, true);
                out.w(s).wln(";");
                EmittedExprInfo::diverging()
            }
            eir::Expr::RawCodeExpr(raw_cod) => {
                out.wln(code!(raw_cod.code(), ";"));
                if raw_cod.divergent() {
                    EmittedExprInfo::diverging()
                } else {
                    EmittedExprInfo::non_diverging()
                }
            }
            eir::Expr::PathExpr(_) | eir::Expr::Literal(_) => {
                // `x;` is a statement in Rust, but C# allows only calls, assignments etc.
                let s = self.emit_expr_str_ast_inner(expr, true);
                out.w("_ = ").w(s).wln(";");
                EmittedExprInfo::non_diverging()
            }
            _ => {
                // Generic expression: emit as expression statement
                let s = self.emit_expr_str_ast_inner(expr, true);
                out.w(s).wln(";");
                EmittedExprInfo::non_diverging() // TODO: emit_expr_str_ast_inner's diverging
            }
        }
    }

    /// `try { .. } catch (E e) { .. }` (see `transformer::results` and `CsError`).
    fn emit_try_catch(
        &self,
        out: &mut Code,
        try_catch: &eir::TryCatchExpr,
        emit_block: impl Fn(&mut Code, &eir::BlockExpr) -> EmittedExprInfo,
    ) -> EmittedExprInfo {
        let error = self.eir_sem.synthetic(try_catch.error()).ty.unwrap();
        out.wln("try {");
        out.indent();
        let block = emit_block(out, try_catch.try_block());
        out.dedent();
        let error = self.cg.cs_error(&error);
        // the variable of an exception is the binding of the pattern itself
        let binding = match try_catch.pat() {
            eir::Pat::IdentPat(ident) if ident.pat().is_none() => self.eir_sem.binding_of(ident),
            _ => None,
        };
        let is_unused = matches!(try_catch.pat(), eir::Pat::WildcardPat(_));
        let exception = match (&error, binding) {
            (CsError::Exception { .. }, Some(binding)) => self.alloc_binding(binding),
            _ => format!("r2cs_e{}", self.inc_match_index()),
        };
        let value = match &error {
            CsError::Never => unreachable!("an error without a value is not caught"),
            CsError::Exception { ty, filter } => {
                match filter {
                    Some(filter) => out.wln(format!("}} catch ({ty} {exception}) when ({filter}({exception})) {{")),
                    None if is_unused => out.wln(format!("}} catch ({ty}) {{")),
                    None => out.wln(format!("}} catch ({ty} {exception}) {{")),
                };
                exception
            }
            CsError::Value { ty } if is_unused => {
                out.wln(format!("}} catch (r2CsRuntime.RustError<{ty}>) {{"));
                exception
            }
            CsError::Value { ty } => {
                out.wln(format!("}} catch (r2CsRuntime.RustError<{ty}> {exception}) {{"));
                format!("{exception}.Error")
            }
            CsError::Param { ty } => {
                out.wln(format!(
                    "}} catch (System.Exception {exception}) when (r2CsRuntime.RustError.Is<{ty}>({exception})) {{"
                ));
                format!("r2CsRuntime.RustError.Get<{ty}>({exception})")
            }
        };
        out.indent();
        if !is_unused && !(matches!(error, CsError::Exception { .. }) && binding.is_some()) {
            self.emit_let_stmt(out, try_catch.pat(), value.into(), Self::emit_unreachable);
        }
        let handler = emit_block(out, try_catch.handler());
        out.dedent();
        out.wln("}");
        block & handler
    }

    fn emit_return_void(&self, out: &mut Code) {
        if self.is_async() || self.ctx.borrow().returns_unit_value {
            out.wln("return default(global::System.ValueTuple); // void");
        } else {
            out.wln("return;");
        }
    }

    fn emit_let_stmt(
        &self,
        out: &mut Code,
        pat: &eir::Pat,
        value_cs: Code,
        else_gen: impl FnOnce(&EirEmitter<'g, 'db>, &mut Code),
    ) {
        let is_unit = matches!(pat, eir::Pat::TuplePat(tuple) if tuple.fields().next().is_none());
        if let eir::Pat::WildcardPat(_) = pat {
            // a discard: `var _ = ..` declares a variable named `_`, which cannot be declared twice
            out.w("_ = ").w(value_cs).wln(";");
        } else if is_unit {
            // `let () = ..`: C# has no pattern for the empty tuple, which always matches
            out.w("_ = ").w(value_cs).wln(";");
        } else if self.is_cs_supported_decl(pat) {
            out.w(self.emit_pattern_ast(pat))
                .w(" = ")
                .w(value_cs)
                .wln(";");
        } else {
            let pattern_cs = self.emit_pattern_ast(pat);

            out.w("if (!(").w(value_cs).w(" is ").w(pattern_cs).w(")) ");
            else_gen(self, out);
        }
    }

    /// If the pattern is a plain binding of a fn pointer, fn item or closure, the binding and its
    /// C# delegate type.
    fn callable_binding(&self, pat: &eir::Pat) -> Option<(Binding<'db>, String)> {
        let eir::Pat::IdentPat(ident) = pat else {
            return None;
        };
        if ident.pat().is_some() || self.eir_sem.resolve_bind_pat_to_const(ident).is_some() {
            return None;
        }
        let binding = self.eir_sem.binding_of(ident)?;
        let ty = self.eir_sem.binding_ty(binding);
        if !(ty.is_fn() || ty.is_closure()) {
            return None;
        }
        Some((binding, self.rust_type_to_cs(&ty)))
    }

    fn is_cs_supported_decl(&self, pat: &eir::Pat) -> bool {
        if let eir::Pat::IdentPat(ident) = pat {
            // `c @ b'0'..=b'9'` is refutable
            return ident.pat().is_none();
        } else if let eir::Pat::WildcardPat(_) = pat {
            return true;
        }
        if let eir::Pat::RefPat(ref_pat) = pat {
            return self.is_cs_supported_decl(&ref_pat.pat());
        }
        if let eir::Pat::TuplePat(tuple) = pat {
            return tuple.fields().all(|field| self.is_cs_supported_decl(field));
        }
        false
    }

    fn emit_unreachable(&self, out: &mut Code) {
        out.wln("throw new Exception(\"unreachable\");");
    }

    fn emit_simple_block_as_stmt(
        &self,
        out: &mut Code,
        block: &eir::BlockExpr,
        option: ExprGenOption,
    ) -> EmittedExprInfo {
        self.emit_block_contents(out, block.statements(), block.tail_expr(), option)
    }

    fn emit_block_contents<'a>(
        &self,
        out: &mut Code,
        statements: impl IntoIterator<Item = &'a eir::Stmt>,
        tail: Option<&eir::Expr>,
        option: ExprGenOption,
    ) -> EmittedExprInfo {
        let mut info = EmittedExprInfo::non_diverging();
        for stmt in statements {
            match stmt {
                eir::Stmt::LetStmt(let_stmt) => {
                    let pat = let_stmt.pat();
                    //let _type_ref = let_stmt.ty();
                    let initializer = let_stmt.initializer();
                    let else_branch = let_stmt.let_else().map(|x| x.block_expr());

                    if let Some(init) = initializer
                        && let Some(else_branch) = else_branch
                        && let Some(call) = self.try_pattern_condition(&init, &pat)
                    {
                        out.w("if (!").w(call).wln(") {").indent();
                        self.emit_simple_block_as_stmt(out, else_branch, option.non_last());
                        out.dedent();
                        out.wln("}");
                    } else if let Some(init) = initializer {
                        let init_str = self.emit_coerced_expr(init, "let");
                        if else_branch.is_none()
                            && let Some((binding, cs_type)) = self.callable_binding(pat)
                        {
                            // `var f = (x) => ...;` cannot be typed by C#: write the delegate type
                            let cs_name = self.alloc_binding(binding);
                            out.wln(code!(cs_type, " ", cs_name, " = ", init_str, ";"));
                        } else if let Some(else_branch) = else_branch {
                            self.emit_let_stmt(out, pat, init_str, |this, out| {
                                out.wln("{").indent();
                                this.emit_simple_block_as_stmt(out, else_branch, option.non_last());
                                out.dedent();
                                out.wln("}");
                            });
                        } else {
                            self.emit_let_stmt(out, pat, init_str, Self::emit_unreachable);
                        }
                    } else {
                        let bindings = self.collect_bindings_in_pat_ast(pat);
                        for b in &bindings {
                            let cs_type = self.rust_type_to_cs(&self.eir_sem.binding_ty(*b));
                            let cs_name = self.alloc_binding(*b);
                            out.wln(format!("{} {};", cs_type, cs_name));
                        }
                    }
                }
                eir::Stmt::ExprStmt(expr_stmt) => {
                    info |= self.emit_expr_as_stmt_ast(out, expr_stmt.expr(), option.non_last());
                }

                eir::Stmt::Item(ast::Item::Fn(fn_)) => {
                    let f = self.eir_sem.to_def(fn_).unwrap();
                    out.wln(format!("// inner fn: {}", f.name(self.db).as_str()));
                    self.add_deferred(f);
                }
                eir::Stmt::Item(ast::Item::Enum(adt)) => {
                    let f = self.eir_sem.to_def(adt).unwrap();
                    out.wln(format!("// inner enum: {}", f.name(self.db).as_str()));
                    self.add_deferred(f);
                    self.add_deferred_derive_consts(f.module(self.db));
                }
                eir::Stmt::Item(ast::Item::Struct(adt)) => {
                    let f = self.eir_sem.to_def(adt).unwrap();
                    out.wln(format!("// inner struct: {}", f.name(self.db).as_str()));
                    self.add_deferred(f);
                    self.add_deferred_derive_consts(f.module(self.db));
                }
                eir::Stmt::Item(ast::Item::Impl(impl_)) => {
                    let f = self.eir_sem.to_def(impl_).unwrap();
                    out.wln("// impl");
                    self.add_deferred(f);
                }
                eir::Stmt::Item(ast::Item::Const(c)) => {
                    let c = self.eir_sem.to_def(c).unwrap();
                    out.wln("// const");
                    self.add_deferred(c);
                }
                eir::Stmt::Item(ast::Item::Trait(t)) => {
                    let t = self.eir_sem.to_def(t).unwrap();
                    out.wln(format!("// inner trait: {}", t.name(self.db).as_str()));
                    self.add_deferred(t);
                }
                eir::Stmt::Item(ast::Item::Static(s)) => {
                    let s = self.eir_sem.to_def(s).unwrap();
                    out.wln("// static");
                    self.add_deferred(s);
                }
                eir::Stmt::Static(eir_static) => {
                    let block = (eir_static.place().first_token().unwrap().parent_ancestors())
                        .find_map(<ast::BlockExpr as syntax::AstNode>::cast)
                        .expect("not in block");
                    out.wln("// static");
                    let block_module = self.eir_sem.module_of_block(&block);
                    self.add_deferred(EirStatic {
                        node: eir_static.clone().into(),
                        module: block_module,
                    });
                }
                eir::Stmt::Item(ast::Item::Use(_)) => {
                    out.wln("// use ****");
                }
                // resolved by HIR (`extern crate serde as _serde;` of serde_derive's expansions)
                eir::Stmt::Item(ast::Item::ExternCrate(_)) => {
                    out.wln("// extern crate");
                }
                eir::Stmt::Item(ast::Item::MacroDef(_)) => {
                    out.wln("// macro ");
                }
                eir::Stmt::Item(ast::Item::MacroRules(_)) => {
                    out.wln("// macro_rules!");
                }
                // resolved by HIR; nothing to declare
                eir::Stmt::Item(ast::Item::TypeAlias(_)) => {
                    out.wln("// type");
                }
                eir::Stmt::Item(item) => {
                    let id = self.unsupported(
                        "r2cs_unsupported_inner_item",
                        "this kind of item in a function body",
                        self.eir_sem.location(item),
                    );
                    out.wln(code!(id, ";"));
                }
            }
        }

        if let Some(tail_expr) = tail {
            info |= self.emit_expr_as_stmt_ast(out, tail_expr, option);
        }

        info
    }

    fn emit_expr_str_ast(&self, expr: &eir::Expr) -> Code {
        self.emit_expr_str_ast_inner(expr, false)
    }

    #[tracing::instrument(skip_all, fields(expr_at = self.eir_sem.location(expr)))]
    fn emit_expr_str_ast_inner(&self, expr: &eir::Expr, statement: bool) -> Code {
        let code = self.emit_expr_str_ast_uncoerced(expr, statement);
        match self.dyn_witness_coercion(expr) {
            Some(wrapper) => code!("new ", wrapper, "(", code, ")"),
            None => code,
        }
    }

    /// `d_Trait<..>.Of<T, W>` if the expression of `T` is coerced to `dyn Trait` of a witness
    /// trait (through a reference or a `Box`), which wraps the value with its witness.
    fn dyn_witness_coercion(&self, expr: &eir::Expr) -> Option<String> {
        let info = self.eir_sem.type_of_expr_opt(expr)?;
        // the pointers on both sides: `&T` to `&dyn Trait`, `Box<T>` to `Box<dyn Trait>`
        let pointee = |ty: &hir::Type<'db>| {
            ty.as_reference().map(|x| x.0).or_else(|| {
                ty.as_adt_with_args().and_then(|(adt, args)| {
                    (Some(adt) == self.cg.lang_items.OwnedBox().map(From::from))
                        .then(|| { args }.remove(0))
                        .flatten()
                })
            })
        };
        let (mut original, mut adjusted) = (info.original, info.adjusted?);
        while let (Some(o), Some(a)) = (pointee(&original), pointee(&adjusted)) {
            (original, adjusted) = (o, a);
        }
        let (trait_, args) = adjusted.as_dyn_trait_with_args()?;
        if !self.cg.is_witness_trait(trait_) || original.as_dyn_trait().is_some() {
            return None;
        }
        // the witnesses of the trait and its supertraits, as `Of` takes them
        let generics = std::iter::once(original.clone()).chain(args.clone()).collect::<Vec<_>>();
        let witnesses = (self.cg.trait_env_goals(trait_).iter())
            .map(|goal| self.cg.witness_cs(&goal.instantiate(self.cg.db, &generics)))
            .collect::<Vec<_>>();
        Some(format!(
            "{}.Of<{}, {}>",
            self.cg.dyn_witness_iface_cs(trait_, args),
            self.rust_type_to_cs(&original),
            witnesses.join(", ")
        ))
    }

    fn emit_expr_str_ast_uncoerced(&self, expr: &eir::Expr, statement: bool) -> Code {
        if matches!(expr, eir::Expr::CallExpr(_))
            && let Some(ty) = self.eir_sem.type_of_expr_opt(expr)
            && let Some(message) = self.cg.unsupported_key_equality(&ty.original)
        {
            return self.unsupported(
                crate::codegen::key_equality::ERROR_ID,
                message,
                self.eir_sem.location(expr),
            );
        }
        match expr {
            //Expr::Missing => "/* missing */default!".into(),
            eir::Expr::Literal(lit) => {
                let literal = self.emit_literal_ast(lit);
                match lit.kind() {
                    // Those literal are target-typed
                    eir::LiteralKind::IntNumber(_) | eir::LiteralKind::FloatNumber(_) => {
                        if let Some(ty) = self.eir_sem.type_of_expr_opt(expr) {
                            let ty = self.rust_type_to_cs(&ty.adjusted());
                            code!("((", ty, ")", literal, ")")
                        } else {
                            literal
                        }
                    }
                    // `u8`: an `int` constant in C#, which is not converted where the type comes
                    // from the literal itself (`var c = cond ? b'a' : b'b';`)
                    eir::LiteralKind::Byte(_) => code!("((byte)", literal, ")"),
                    _ => literal,
                }
            }
            eir::Expr::PathExpr(path)
                if let eir::Path::Synthetic(_) = path.path()
                    && let Some(binding) = self.eir_sem.resolve_path_binding(path.path()) =>
            {
                self.binding_name(binding).into()
            }
            eir::Expr::PathExpr(path) => match self.eir_sem.resolve_path_with_subst(path.path()) {
                None => self.unsupported(
                    "r2cs_unsupported_path",
                    format!("unresolved path `{}`", path.syntax_text()),
                    self.eir_sem.location(expr),
                ),
                Some((hir::PathResolution::Def(hir::ModuleDef::Function(f)), _))
                    if let Some(what) = self.cg.str_offset_function(f) =>
                {
                    self.unsupported(
                        str_offsets::ERROR_ID,
                        str_offsets::message(&what),
                        self.eir_sem.location(expr),
                    )
                }
                Some((hir::PathResolution::Def(hir::ModuleDef::Function(f)), _))
                    if let Some(what) = self.cg.subslice_function(f) =>
                {
                    self.unsupported(
                        subslices::ERROR_ID,
                        subslices::message(&what),
                        self.eir_sem.location(expr),
                    )
                }
                Some((hir::PathResolution::Def(hir::ModuleDef::Function(f)), args)) => {
                    let args = args.unwrap_or_default();
                    // as a value, the function gives the `Result` that its type has
                    if self.cg.throws(f) {
                        return self.emit_throwing_function_value(f, args, expr);
                    }
                    match self.resolve_function(f, args) {
                        // simple: path simply represents static or module functions
                        ResolvedFunction::Static {
                            self_ty,
                            trait_: _,
                            function_name,
                            generic_sources,
                            generic_args: args,
                            args_map: None,
                        } => {
                            let mut path = self.static_access_cs(&self_ty);
                            path.push('.');
                            path.push_str(&function_name);
                            path = generic_args(
                                path,
                                self.map_cs_type_param_source(&generic_sources, &args),
                            );
                            path.into()
                        }
                        // with the type arguments, which C# cannot infer from a method group
                        ResolvedFunction::ModuleFunction {
                            function_path,
                            generic_sources,
                            generic_args: args,
                            args_map: None,
                        } => generic_args(
                            function_path,
                            self.map_cs_type_param_source(&generic_sources, &args),
                        )
                        .into(),

                        // other cases require wrapping with lambda expression
                        resolved => {
                            let num_params = f.num_params(self.db);

                            code!(
                                "((",
                                join((0..num_params).map(|i| fcode!("_p_{i}")), ", "),
                                ") => ",
                                self.emit_call_expr(
                                    resolved,
                                    (0..num_params).map(|i| fcode!("_p_{i}"))
                                ),
                                ")"
                            )
                        }
                    }
                }
                Some((hir::PathResolution::Def(module_def), _))
                    if let Some(def) = ConstructableDef::from_module_def(module_def) =>
                {
                    let expr_type = self.eir_sem.type_of_expr(expr).original;
                    if let Some(constant) = self.identifier_constant(&def, false) {
                        return constant.into();
                    }
                    if let Some(value) = self.cs_type_variant_value(&def) {
                        return match def.kind(self.db) {
                            StructKind::Unit => code!("(", value, ")"),
                            // the variant as a function
                            _ => code!("(r2cs_v => ", value.replace("{0}", "r2cs_v"), ")"),
                        };
                    }
                    match def.kind(self.db) {
                        StructKind::Unit => {
                            let ty_args = expr_type.expect_adt_of(def.adt(self.db));
                            fcode!("{}", self.cg.unit_value_cs(&Constructable::new(def, ty_args)))
                        }
                        StructKind::Tuple => {
                            let ret_ty = expr_type.as_callable(self.db).unwrap().return_type(self.db);
                            let ty_args = ret_ty.expect_adt_of(def.adt(self.db));
                            fcode!("{}", self.cg.constructor_cs(&Constructable::new(def, ty_args)))
                        }
                        kind => self.unsupported(
                            "r2cs_unsupported_path",
                            format!("a {kind:?} struct or variant as a value"),
                            self.eir_sem.location(path),
                        ),
                    }
                }
                Some((hir::PathResolution::SelfType(impl_), _))
                    if let self_ty = impl_.self_ty(self.db)
                        && let Some(hir::Adt::Struct(struct_)) = self_ty.as_adt() =>
                {
                    let def = ConstructableDef::from(struct_);
                    let expr_type = self.eir_sem.type_of_expr(expr).original;
                    match def.kind(self.db) {
                        StructKind::Unit => {
                            let ty_args = expr_type.expect_adt_of(def.adt(self.db));
                            fcode!("{}", self.cg.unit_value_cs(&Constructable::new(def, ty_args)))
                        }
                        StructKind::Tuple => {
                            let ret_ty = expr_type.as_callable(self.db).unwrap().return_type(self.db);
                            let ty_args = ret_ty.expect_adt_of(def.adt(self.db));
                            fcode!("{}", self.cg.constructor_cs(&Constructable::new(def, ty_args)))
                        }
                        kind => self.unsupported(
                            "r2cs_unsupported_path",
                            format!("a {kind:?} struct or variant as a value"),
                            self.eir_sem.location(path),
                        ),
                    }
                }
                Some((hir::PathResolution::SelfType(_), _)) => self.unsupported(
                    "r2cs_unsupported_path",
                    "`Self` of this type as a value",
                    self.eir_sem.location(expr),
                ),
                Some((hir::PathResolution::Local(local), _)) => {
                    self.binding_name(Binding::Local(local)).into()
                }
                // `R::CONST` of a witness trait: the method of the witness
                Some((hir::PathResolution::Def(hir::ModuleDef::Const(const_)), Some(args)))
                    if let hir::ItemContainer::Trait(trait_) = hir::HasContainer::container(&const_, self.db)
                        && self.is_witness_trait(trait_) =>
                {
                    let goal = WitnessGoal::new(trait_, args);
                    let name = names::const_name(const_.name(self.db).unwrap().as_str());
                    fcode!("{}.{name}()", self.witness_receiver_cs(&goal, &name))
                }
                Some((hir::PathResolution::Def(hir::ModuleDef::Const(const_)), _)) => {
                    self.const_path_cs(const_).into()
                }
                Some((hir::PathResolution::Def(hir::ModuleDef::Static(static_)), _)) => {
                    let mut path = self.module_class_cs(static_.module(self.db));
                    path.push('.');
                    path.push_str(&names::static_name(static_.name(self.db).as_str()));
                    path.into()
                }
                Some((hir::PathResolution::TypeParam(_param), _)) => self.unsupported(
                    "r2cs_unsupported_path",
                    "a type parameter as a value",
                    self.eir_sem.location(expr),
                ),

                Some((resolved, _)) => self.unsupported(
                    "r2cs_unsupported_path",
                    format!("a path to {resolved:?} as a value"),
                    self.eir_sem.location(expr),
                ),
            },
            eir::Expr::FieldExpr(field_expr) => {
                let receiver_part = field_expr.expr();
                let receiver_type = self.eir_sem.type_of_expr(receiver_part);
                let receiver = self.emit_adjusted(
                    self.emit_expr_str_ast(receiver_part),
                    receiver_type,
                    || format!("access {}", field_expr.name_ref().text()),
                );
                match self.eir_sem.resolve_field(field_expr) {
                    None => self.unsupported(
                        "r2cs_unsupported_field",
                        format!("unresolved field `{}`", field_expr.name_ref().text()),
                        self.eir_sem.location(field_expr),
                    ),
                    // the wrapper of serde_derive is its value (see `serde_deserialize_with`)
                    Some(Either::Left(field)) if crate::codegen::serde_deserialize_with::is_wrapped_value(field, self.db) => {
                        receiver
                    }
                    Some(Either::Left(field)) => {
                        code!(receiver, ".", self.field_name(&field))
                    }
                    Some(Either::Right(field)) => {
                        code!(receiver, ".Item", field.index + 1)
                    }
                }
            }
            eir::Expr::CallExpr(call_expr) => {
                let callee = call_expr.expr();
                let args = call_expr.arg_list().args();
                // `mem::replace` / `take` / `swap` places are passed by C# `ref`
                // `mem::replace(r, v)` through a reference variable to an object whose contents
                // can be replaced (`*r = v`)
                if let eir::Expr::PathExpr(path_expr) = &callee
                    && let Some(PathResolution::Def(ModuleDef::Function(f))) =
                        self.eir_sem.resolve_path(path_expr.path())
                    && Some(f) == self.cg.lang_items.mem_replace()
                    && let [target, value] = args.clone().collect::<Vec<_>>()[..]
                    && !matches!(target, eir::Expr::RefExpr(_))
                    && let Some(target_ty) = self.eir_sem.type_of_expr_opt(target)
                    && let Some((pointee, _)) = target_ty.original.as_reference()
                    && self.is_replaceable_in_place(&pointee)
                {
                    let target = self.emit_expr_str_ast(target);
                    let value = self.emit_expr_str_ast(value);
                    return code!(target, ".replace(", value, ")");
                }
                // `mem::take(r)`: `replace` with the `Default` of the type
                if let eir::Expr::PathExpr(path_expr) = &callee
                    && let Some(PathResolution::Def(ModuleDef::Function(f))) =
                        self.eir_sem.resolve_path(path_expr.path())
                    && Some(f) == self.cg.lang_items.mem_take()
                    && let [target] = args.clone().collect::<Vec<_>>()[..]
                    && !matches!(target, eir::Expr::RefExpr(_))
                    && let Some(target_ty) = self.eir_sem.type_of_expr_opt(target)
                    && let Some((pointee, _)) = target_ty.original.as_reference()
                    && self.is_replaceable_in_place(&pointee)
                    && let Some(default) = self.cg.lang_items.Default()
                {
                    let receiver = self.cg.witness_receiver_cs(&WitnessGoal::new(default, vec![pointee]), "m_Default");
                    let target = self.emit_expr_str_ast(target);
                    return code!(target, ".replace(", receiver, ".m_Default())");
                }
                // `mem::swap(a, b)`: `a` takes the contents of `b`, and `b` the old ones of `a`
                if let eir::Expr::PathExpr(path_expr) = &callee
                    && let Some(PathResolution::Def(ModuleDef::Function(f))) =
                        self.eir_sem.resolve_path(path_expr.path())
                    && Some(f) == self.cg.lang_items.mem_swap()
                    && let [a, b] = args.clone().collect::<Vec<_>>()[..]
                    && !matches!(a, eir::Expr::RefExpr(_))
                    && !matches!(b, eir::Expr::RefExpr(_))
                    && let Some(a_ty) = self.eir_sem.type_of_expr_opt(a)
                    && let Some((pointee, _)) = a_ty.original.as_reference()
                    && self.is_replaceable_in_place(&pointee)
                    && matches!(a, eir::Expr::PathExpr(_))
                {
                    // `a` is a variable: evaluated twice
                    let a = self.emit_expr_str_ast(a);
                    let b = self.emit_expr_str_ast(b);
                    return code!(a, ".set(", b, ".replace(", a.clone(), "))");
                }
                let place_args = match &callee {
                    eir::Expr::PathExpr(path_expr) => match self
                        .eir_sem
                        .resolve_path(path_expr.path())
                    {
                        Some(PathResolution::Def(ModuleDef::Function(f))) => self.mem_place_args(f),
                        _ => 0,
                    },
                    _ => 0,
                };
                let ref_string = if let eir::Expr::PathExpr(path_expr) = &callee
                    && let Some(PathResolution::Def(ModuleDef::Function(f))) =
                        self.eir_sem.resolve_path(path_expr.path())
                {
                    self.cg.takes_ref_string(f)
                } else {
                    false
                };
                let args_codes = args.into_iter().enumerate().map(|(i, a)| {
                    if i < place_args {
                        return self.emit_mem_place_arg(a);
                    }
                    if i == 0 && ref_string {
                        return self.emit_ref_string(a);
                    }
                    let mut code = self.emit_expr_str_ast(a);
                    if let Some(ty) = self.eir_sem.type_of_expr_opt(a) {
                        code = self.emit_adjusted(code, ty, || "calling".to_string());
                    }
                    self.check_autoref_mut(a, code)
                });

                if let eir::Expr::PathExpr(path_expr) = &callee {
                    match self.eir_sem.resolve_path_with_subst(path_expr.path()) {
                        Some((PathResolution::Def(def), _))
                            if let Some(def) = ConstructableDef::from_module_def(def) =>
                        {
                            if let Some(value) = self.cs_type_variant_value(&def)
                                && let Some((before, after)) = value.split_once("{0}")
                            {
                                return code!("(", before, join(args_codes, ", "), after, ")");
                            }
                            // `Cow<str>` and `Cow<Path>` are the string itself
                            if Some(def.adt(self.db)) == self.cg.lang_items.Cow().map(Into::into)
                                && self.rust_type_to_cs(&self.eir_sem.type_of_expr(expr).original) == "string"
                            {
                                return code!(join(args_codes, ", "));
                            }
                            let expr_type = self.eir_sem.type_of_expr(expr).original;
                            let generic_args = expr_type.expect_adt_of(def.adt(self.db));
                            let constructor =
                                self.cg.constructor_cs(&Constructable::new(def, generic_args));
                            return code!(constructor, "(", join(args_codes, ", "), ")");
                        }
                        // a hole of a format string
                        _ if let eir::Path::BuiltinItem(
                            builtin @ (eir::BuiltinItem::DisplayStr | eir::BuiltinItem::DebugStr),
                        ) = path_expr.path()
                            && let [arg] = &call_expr.arg_list().args().collect::<Vec<_>>()[..] =>
                        {
                            return self.emit_format_hole(builtin, arg);
                        }
                        _ if let eir::Path::BuiltinItem(builtin) = path_expr.path()
                            && let Some(resolved) = self.resolve_builtin_function(builtin) =>
                        {
                            return self.emit_call_expr(resolved, args_codes);
                        }
                        // undefined behavior if reached: a panic, as `unreachable!()`
                        Some((PathResolution::Def(ModuleDef::Function(f)), _))
                            if Some(f) == self.cg.lang_items.unreachable_unchecked() =>
                        {
                            return code!(
                                "throw new PanicException(\"internal error: entered unreachable code\")"
                            );
                        }
                        Some((PathResolution::Def(ModuleDef::Function(f)), _))
                            if let Some(method) = self.ref_into_iter_method(f) =>
                        {
                            let mut args_codes = args_codes;
                            let receiver = args_codes.next().unwrap();
                            return code!(receiver, ".", method, "()");
                        }
                        // `s.split_once('.')`: a literal pattern calls the method for `&str`, which
                        // the one for `char` calls, without making a `Rune`
                        Some((PathResolution::Def(ModuleDef::Function(f)), subst))
                            if self.cg.is_str_pattern_method(f)
                                && let [_, eir::Expr::Literal(literal)] =
                                    call_expr.arg_list().args().collect::<Vec<_>>()[..]
                                && let eir::LiteralKind::Char(c) = literal.kind()
                                && let Some(c) = c.value().ok().filter(|&c| c <= '\u{ffff}') =>
                        {
                            let receiver = args_codes.into_iter().next().unwrap();
                            let pattern = code!("\"", escape_cs(&c.to_string()), "\"");
                            let resolved = self.resolve_function(f, subst.unwrap_or_default());
                            return self.emit_call_expr(resolved, [receiver, pattern].into_iter());
                        }
                        Some((PathResolution::Def(ModuleDef::Function(f)), _))
                            if let Some(what) = self.cg.str_offset_function(f) =>
                        {
                            return self.unsupported(
                                str_offsets::ERROR_ID,
                                str_offsets::message(&what),
                                self.eir_sem.location(expr),
                            );
                        }
                        Some((PathResolution::Def(ModuleDef::Function(f)), _))
                            if let Some(what) = self.cg.subslice_function(f) =>
                        {
                            return self.unsupported(
                                subslices::ERROR_ID,
                                subslices::message(&what),
                                self.eir_sem.location(expr),
                            );
                        }
                        Some((PathResolution::Def(ModuleDef::Function(f)), _))
                            if let Some(code) =
                                self.emit_string_method(f, &call_expr.arg_list().args().into_iter().collect::<Vec<_>>(), expr, statement) =>
                        {
                            return code;
                        }
                        // `deserializer.deserialize_*(visitor)` with the input of serde fixed
                        Some((PathResolution::Def(ModuleDef::Function(f)), _))
                            if let args = call_expr.arg_list().args().into_iter().collect::<Vec<_>>()
                                && let [deserializer, .., visitor] = args[..]
                                && let Some(deserializer_ty) = self.eir_sem.type_of_expr_opt(deserializer)
                                && let Some(visitor_ty) = self.eir_sem.type_of_expr_opt(visitor)
                                && let Some(visit) =
                                    self.cg.direct_visit(f, &deserializer_ty.adjusted(), &visitor_ty.adjusted()) =>
                        {
                            let args_codes = args_codes.collect::<Vec<_>>();
                            let code = visit.emit(
                                args_codes[0].clone(),
                                args_codes[args_codes.len() - 1].clone(),
                            );
                            return if statement { code!("_ = ", code) } else { code };
                        }
                        Some((PathResolution::Def(ModuleDef::Function(f)), subst)) => {
                            let generics = subst.unwrap_or_else(|| {
                                // this is builtin derive. all except for Hash::hash implementation
                                if *f.name(self.db).symbol() == sym::hash {
                                    vec![hir::Type::error(self.db, f.krate(self.db))]
                                } else {
                                    vec![]
                                }
                            });
                            let into_iter_args = self.into_iterator_args(f, call_expr);
                            let fixed_conversions = self.fixed_conversions(f, call_expr, expr);
                            let args_codes = args_codes.enumerate().map(|(i, code)| {
                                if into_iter_args.contains(&i) {
                                    code!("(", code, ").m_IntoIter()")
                                } else if let Some((before, after)) = fixed_conversions.get(&i) {
                                    code!(before.clone(), code, after.clone())
                                } else {
                                    code
                                }
                            });
                            let resolved = self.resolve_function(f, generics);
                            return self.emit_call_expr(resolved, args_codes);
                        }
                        _ => {}
                    }
                }

                let callee_str = self.emit_expr_str_ast(callee);
                code!(callee_str, "(", join(args_codes, ", "), ")")
            }
            eir::Expr::AwaitExpr(await_expr) => {
                let inner_str = self.emit_expr_str_ast(await_expr.expr());
                if statement {
                    code!("await ", inner_str)
                } else {
                    code!("(await ", inner_str, ")")
                }
            }
            eir::Expr::BinExpr(bin_expr)
                if bin_expr.op_kind() == (BinaryOp::Assignment { op: None })
                    && let eir::Expr::PrefixExpr(deref) = bin_expr.lhs()
                    && deref.op_kind() == UnaryOp::Deref
                    && let Some(target) = self.eir_sem.type_of_expr_opt(deref.expr())
                    && target.original.is_reference() =>
            {
                // `*r = v` through a reference: the C# reference is the object, so replace its
                // contents. Only enums (union wrappers with `set`) and `Vec` (with a
                // hand-written `set`) can be.
                let (pointee, _) = target.original.as_reference().unwrap();
                let rhs_code = self.emit_expr_str_ast(bin_expr.rhs());
                if self.is_replaceable_in_place(&pointee) {
                    let code = code!(self.emit_expr_str_ast(deref.expr()), ".set(", rhs_code, ")");
                    self.check_place_write(bin_expr.lhs(), expr, code)
                } else {
                    diagnostics::error(
                        "r2cs_unsupported_assignment_through_reference",
                        "assignment through a reference is supported only for `Vec` and enums with fields",
                        self.eir_sem.location(expr),
                    );
                    code!(
                        "r2cs_unsupported_assignment_through_reference(",
                        rhs_code,
                        ")"
                    )
                }
            }
            eir::Expr::BinExpr(bin_expr) => {
                let lhs_code = self.emit_expr_str_ast(bin_expr.lhs());
                let mut rhs_code = if bin_expr.op_kind() == (BinaryOp::Assignment { op: None }) {
                    self.emit_coerced_expr(bin_expr.rhs(), "assignment")
                } else {
                    self.emit_expr_str_ast(bin_expr.rhs())
                };
                if let BinaryOp::ArithOp(ArithOp::Shl | ArithOp::Shr)
                | BinaryOp::Assignment {
                    op: Some(ArithOp::Shl | ArithOp::Shr),
                } = bin_expr.op_kind()
                {
                    rhs_code = self.shift_amount(bin_expr.rhs(), rhs_code);
                }
                // the comparisons of the types other than the C# primitives call the witness of
                // `PartialEq` / `PartialOrd`
                if let BinaryOp::CmpOp(cmp) = bin_expr.op_kind()
                    && let Some(witness) = self.cmp_witness(&bin_expr.lhs(), &bin_expr.rhs(), cmp)
                {
                    use eir::{CmpOp, Ordering};
                    let method = match cmp {
                        CmpOp::Eq { negated: false } => "m_Eq",
                        CmpOp::Eq { negated: true } => "m_Ne",
                        CmpOp::Ord { ordering: Ordering::Less, strict: true } => "m_Lt",
                        CmpOp::Ord { ordering: Ordering::Less, strict: false } => "m_Le",
                        CmpOp::Ord { ordering: Ordering::Greater, strict: true } => "m_Gt",
                        CmpOp::Ord { ordering: Ordering::Greater, strict: false } => "m_Ge",
                    };
                    let receiver = self.cg.witness_receiver_cs(&witness, method);
                    return code!(receiver, ".", method, "(", lhs_code, ", ", rhs_code, ")");
                }
                let op_str = match bin_expr.op_kind() {
                    BinaryOp::ArithOp(ArithOp::Add) => "+",
                    BinaryOp::ArithOp(ArithOp::Mul) => "*",
                    BinaryOp::ArithOp(ArithOp::Sub) => "-",
                    BinaryOp::ArithOp(ArithOp::Div) => "/",
                    BinaryOp::ArithOp(ArithOp::Rem) => "%",
                    BinaryOp::ArithOp(ArithOp::Shl) => "<<",
                    BinaryOp::ArithOp(ArithOp::Shr) => ">>",
                    BinaryOp::ArithOp(ArithOp::BitXor) => "^",
                    BinaryOp::ArithOp(ArithOp::BitOr) => "|",
                    BinaryOp::ArithOp(ArithOp::BitAnd) => "&",
                    BinaryOp::CmpOp(c) => {
                        use eir::{CmpOp, Ordering};
                        match c {
                            CmpOp::Eq { negated: false } => "==",
                            CmpOp::Eq { negated: true } => "!=",
                            CmpOp::Ord {
                                ordering: Ordering::Less,
                                strict: true,
                            } => "<",
                            CmpOp::Ord {
                                ordering: Ordering::Less,
                                strict: false,
                            } => "<=",
                            CmpOp::Ord {
                                ordering: Ordering::Greater,
                                strict: true,
                            } => ">",
                            CmpOp::Ord {
                                ordering: Ordering::Greater,
                                strict: false,
                            } => ">=",
                        }
                    }
                    BinaryOp::LogicOp(LogicOp::And) => "&&",
                    BinaryOp::LogicOp(LogicOp::Or) => "||",

                    BinaryOp::Assignment { op } => match op {
                        None => "=",
                        Some(ArithOp::Add) => "+=",
                        Some(ArithOp::Mul) => "*=",
                        Some(ArithOp::Sub) => "-=",
                        Some(ArithOp::Div) => "/=",
                        Some(ArithOp::Rem) => "%=",
                        Some(ArithOp::Shl) => "<<=",
                        Some(ArithOp::Shr) => ">>=",
                        Some(ArithOp::BitXor) => "^=",
                        Some(ArithOp::BitOr) => "|=",
                        Some(ArithOp::BitAnd) => "&=",
                    },
                };
                let code = if statement {
                    code!(lhs_code, " ", op_str, " ", rhs_code)
                } else {
                    code!("(", lhs_code, " ", op_str, " ", rhs_code, ")")
                };
                match bin_expr.op_kind() {
                    BinaryOp::Assignment { .. } => {
                        self.check_place_write(bin_expr.lhs(), expr, code)
                    }
                    BinaryOp::ArithOp(_) => self.cast_back_promoted(expr, code),
                    _ => code,
                }
            }
            eir::Expr::PrefixExpr(prefix_expr) => {
                let inner_str = self.emit_expr_str_ast(prefix_expr.expr());

                match prefix_expr.op_kind() {
                    UnaryOp::Deref => code!(
                        "(/* deref_op */",
                        self.emit_adjusted(
                            inner_str,
                            {
                                let outer_type = self.eir_sem.type_of_expr(expr);
                                let inner_type = self.eir_sem.type_of_expr(prefix_expr.expr());
                                // the type of `*x` itself: its own adjustment (a coercion
                                // where it is used) is applied by the use
                                hir::TypeInfo {
                                    adjusted: Some(outer_type.original)
                                        .take_if(|adjusted| adjusted != &inner_type.original),
                                    original: inner_type.original,
                                }
                            },
                            || "deref".to_string()
                        ),
                        ")"
                    ),
                    UnaryOp::Not if self.is_bitwise_not(expr) => {
                        self.cast_back_promoted(expr, code!("(~(", inner_str, "))"))
                    }
                    // parenthesized, as casts are: a prefix operator binds looser than a member access
                    // (`(-x).abs()`)
                    UnaryOp::Not => code!("(!(", inner_str, "))"),
                    // `-128i8`: `(sbyte)128` is out of range before the negation. The negation is in
                    // parentheses: `(nint)-1` is a subtraction for a type that is not a keyword
                    UnaryOp::Neg
                        if let eir::Expr::Literal(lit) = prefix_expr.expr()
                            && let eir::LiteralKind::IntNumber(_) = lit.kind()
                            && let Some(ty) = self.eir_sem.type_of_expr_opt(expr) =>
                    {
                        let ty = self.rust_type_to_cs(&ty.adjusted());
                        code!("((", ty, ")(-", self.emit_literal_ast(lit), "))")
                    }
                    UnaryOp::Neg => self.cast_back_promoted(expr, code!("(-(", inner_str, "))")),
                }
            }
            eir::Expr::RefExpr(ref_expr) => {
                let code = self.emit_expr_str_ast(ref_expr.expr());
                self.check_mut_ref_creation(ref_expr, expr, code)
            }
            eir::Expr::CastExpr(cast_expr) => {
                let ty = self.eir_sem.resolve_type(cast_expr.ty()).unwrap();
                let code = self.emit_expr_str_ast(cast_expr.expr());
                self.emit_cast(cast_expr.expr(), &ty, code)
            }
            eir::Expr::IfExpr(if_expr) => self.emit_if_expr_as_expr(if_expr, expr),
            eir::Expr::BlockExpr(block_expr) => match block_expr.modifier() {
                None => self.emit_simple_block_as_expr(block_expr, expr),
                Some(eir::BlockModifier::Unsafe) => {
                    self.emit_simple_block_as_expr(block_expr, expr)
                }
                // as `TryCatchExpr` below
                Some(eir::BlockModifier::Label(_))
                    if let Some(info) = self.eir_sem.type_of_expr_opt(expr) =>
                {
                    let mut block = block_expr.clone();
                    implicit_returns::block_breaks_to_returns(&mut block);
                    let mut body = Code::new();
                    self.emit_block_with_return(&mut body, &block);
                    self.statements_as_expr(&info.original, body)
                }
                Some(eir::BlockModifier::Async) => {
                    let mut body_code = Code::new();
                    let return_type = (self.eir_sem.type_of_expr(expr))
                        .adjusted()
                        .future_output(self.db)
                        .unwrap();

                    let return_type_cs = self.rust_type_to_cs(&return_type);
                    {
                        let _scope = self.new_ctx(CodeContext {
                            is_async: true,
                            returning: return_type,
                            returns_by_exception: false,
                            returns_unit_value: false,
                            try_pattern: false,
                        });
                        self.emit_returning_block(&mut body_code, block_expr);
                    }

                    code!(
                        "RustTask.New<",
                        return_type_cs,
                        ">(async () => {\n",
                        indent,
                        body_code,
                        dedent,
                        "})"
                    )
                }
                Some(modifier) => panic!(
                    "Unsupported block modifier: {} at {}",
                    match modifier {
                        eir::BlockModifier::Async => "async",
                        eir::BlockModifier::Unsafe => "unsafe",
                        //eir::BlockModifier::Try { .. } => "try",
                        eir::BlockModifier::Const => "const",
                        eir::BlockModifier::AsyncGen => "async gen",
                        eir::BlockModifier::Gen => "gen",
                        eir::BlockModifier::Label(_) => "label",
                    },
                    self.eir_sem.location(expr)
                ),
            },
            eir::Expr::TupleExpr(tuple_expr) => {
                if tuple_expr.fields().next().is_none() {
                    "default(global::System.ValueTuple)".into()
                } else {
                    let parts = tuple_expr.fields().map(|e| self.emit_coerced_expr(e, "tuple"));
                    if tuple_expr.fields().nth(1).is_none() {
                        // C# has no literal of a tuple with one element
                        code!("global::System.ValueTuple.Create(", join(parts, ", "), ")")
                    } else {
                        code!("(", join(parts, ", "), ")")
                    }
                }
            }
            eir::Expr::RecordExpr(record_expr) => {
                let c = match self.eir_sem.resolve_variant(record_expr) {
                    None => {
                        return self.unsupported(
                            "r2cs_unsupported_record_expr",
                            "a struct construction whose type is unknown",
                            self.eir_sem.location(expr),
                        );
                    }
                    // the wrapper of serde_derive is its value (see `serde_deserialize_with`)
                    Some(hir::Variant::Struct(s))
                        if crate::codegen::serde_deserialize_with::is_deserialize_with_wrapper(s, self.db)
                            && let Some(value) = (record_expr.record_expr_field_list().fields())
                                .find(|f| f.field_name().is_some_and(|name| name.text() == "value")) =>
                    {
                        return self.emit_coerced_expr(value.expr(), "field");
                    }
                    Some(variant) if let Some(def) = ConstructableDef::from_variant(variant) => {
                        let ty_args = (self.eir_sem.type_of_expr(expr).original)
                            .expect_adt_of(def.adt(self.db));

                        Constructable::new(def, ty_args)
                    }
                    Some(_) => {
                        return self.unsupported(
                            "r2cs_unsupported_record_expr",
                            "a union construction",
                            self.eir_sem.location(expr),
                        );
                    }
                };
                if let Some(constructor) = self.cg.exception_constructor(&c.def) {
                    let args = (record_expr.record_expr_field_list().fields())
                        .filter(|&f| self.check_cfg(f))
                        .map(|f| {
                            let name = names::field_name(f.field_name().unwrap().text());
                            code!(name, ": ", self.emit_coerced_expr(f.expr(), "field"))
                        });
                    return code!(constructor, "(", join(args, ", "), ")");
                }
                let type_name = self.constructable_name_cs(&c);

                let field_inits = record_expr
                    .record_expr_field_list()
                    .fields()
                    .filter(|&f| self.check_cfg(f))
                    .map(|f| {
                        let cs_f = names::field_name(f.field_name().unwrap().text());
                        let field = c
                            .fields(self.db)
                            .into_iter()
                            .find(|x| x.name(self.db).as_str() == f.field_name().unwrap().text());
                        let _cs_ty = field
                            .map(|f| self.rust_type_to_cs(&f.ty(self.db)))
                            .unwrap_or_else(|| "object /*unknown field type*/".into());
                        let val = self.emit_coerced_expr(f.expr(), "field");
                        code!(cs_f, " = (", val, ")")
                    });
                let construction = code!(
                    "new ",
                    type_name,
                    "() {\n",
                    indent,
                    join(field_inits, ", \n"),
                    "\n",
                    dedent,
                    "}"
                );
                if let ConstructableDef::EnumVariant(_) = c.def {
                    // the case class is converted to the union only where the union is expected,
                    // so `var x = new v_Variant() {..}` would be of the case class
                    let enum_ty = self.rust_type_to_cs(&self.eir_sem.type_of_expr(expr).original);
                    code!("((", enum_ty, ")", construction, ")")
                } else {
                    construction
                }
            }
            eir::Expr::IndexExpr(index_expr)
                if let Some(what) = self.cg.str_offset_index(
                    &self.eir_sem.type_of_expr(index_expr.base()).adjusted(),
                    &self.eir_sem.type_of_expr(index_expr.index()).original,
                ) =>
            {
                self.unsupported(
                    str_offsets::ERROR_ID,
                    str_offsets::message(&what),
                    self.eir_sem.location(expr),
                )
            }
            eir::Expr::IndexExpr(index_expr)
                if let Some(what) = self.cg.subslice_index(
                    &self.eir_sem.type_of_expr(index_expr.base()).adjusted(),
                    &self.eir_sem.type_of_expr(index_expr.index()).original,
                ) =>
            {
                self.unsupported(
                    subslices::ERROR_ID,
                    subslices::message(&what),
                    self.eir_sem.location(expr),
                )
            }
            eir::Expr::IndexExpr(index_expr) => {
                // the base is autoderefed to the indexed type (`stack[1]` of a `Deref` to `Vec`)
                let base_str = self.emit_adjusted(
                    self.emit_expr_str_ast(index_expr.base()),
                    self.eir_sem.type_of_expr(index_expr.base()),
                    || "index".to_string(),
                );
                // `s[..]`: the whole string (see `str_offsets` for the others)
                let base_ty = self.eir_sem.type_of_expr(index_expr.base()).adjusted();
                if self.is_cs_string(&Self::strip_references(base_ty)) {
                    return base_str;
                }
                let idx_str = self.emit_expr_str_ast(index_expr.index());
                // an index that is written to (`a[i] = v`, `&mut a[i]`) is `IndexMut`
                // TODO: the method returns the value, so writing to a value type element (`a[i] =
                //  v` of `u32`) does not write it back
                let mutable = self.eir_sem.is_index_mut(index_expr);
                match self.index_witness(index_expr.base(), index_expr.index(), mutable) {
                    Some(witness) => {
                        let method = if mutable { "m_IndexMut" } else { "m_Index" };
                        let receiver = self.cg.witness_receiver_cs(&witness, method);
                        code!(receiver, ".", method, "(", base_str, ", ", idx_str, ")")
                    }
                    None => match self.list_element_to_index(index_expr) {
                        // with `--cs-lists`, the indexer of C#: an element of a `List<T>`
                        // cannot be taken by `ref`
                        Some((element, true)) if mutable => code!(
                            "((System.Collections.Generic.IList<",
                            self.cg.rust_type_to_cs(&element),
                            ">)",
                            base_str,
                            ")[(int)(",
                            idx_str,
                            ")]"
                        ),
                        Some(_) => code!(base_str, "[(int)(", idx_str, ")]"),
                        None => code!(base_str, ".Index(", idx_str, ")"),
                    },
                }
            }
            eir::Expr::RangeExpr(range_expr) => {
                fn single_generics<'db>(sem: &EirSemantics<'db>, expr: &eir::Expr) -> Type<'db> {
                    let [type_] = <[_; 1]>::try_from(
                        sem.type_of_expr(expr)
                            .original
                            .as_adt_with_args()
                            .unwrap()
                            .1,
                    )
                    .unwrap();
                    type_.unwrap()
                }

                match (range_expr.start(), range_expr.op_kind(), range_expr.end()) {
                    (Some(start), RangeOp::Exclusive, Some(end)) => {
                        code!(
                            "Range<",
                            self.rust_type_to_cs(&single_generics(&self.eir_sem, expr)),
                            ">.NewRange(",
                            self.emit_expr_str_ast(start),
                            ", ",
                            self.emit_expr_str_ast(end),
                            ")"
                        )
                    }
                    (Some(start), RangeOp::Inclusive, Some(end)) => {
                        code!(
                            "Range<",
                            self.rust_type_to_cs(&single_generics(&self.eir_sem, expr)),
                            ">.NewRangeInclusive(",
                            self.emit_expr_str_ast(start),
                            ", ",
                            self.emit_expr_str_ast(end),
                            ")"
                        )
                    }
                    (Some(start), _, None) => {
                        code!(
                            "Range<",
                            self.rust_type_to_cs(&single_generics(&self.eir_sem, expr)),
                            ">.NewRangeFrom(",
                            self.emit_expr_str_ast(start),
                            ")"
                        )
                    }
                    (None, _, None) => {
                        code!("RangeFull.NewRangeFull()")
                    }
                    (None, RangeOp::Exclusive, Some(end)) => {
                        code!(
                            "Range<",
                            self.rust_type_to_cs(&single_generics(&self.eir_sem, expr)),
                            ">.NewRangeTo(",
                            self.emit_expr_str_ast(end),
                            ")"
                        )
                    }
                    (None, RangeOp::Inclusive, Some(end)) => {
                        code!(
                            "Range<",
                            self.rust_type_to_cs(&single_generics(&self.eir_sem, expr)),
                            ">.NewRangeToInclusive(",
                            self.emit_expr_str_ast(end),
                            ")"
                        )
                    }
                }
            }
            eir::Expr::ArrayRepeatExpr(repeat) => {
                let val = self.emit_expr_str_ast(repeat.initializer());
                let len = self.emit_expr_str_ast(repeat.repeat());
                // the element is `Copy` (or a const): the copies are the C# value
                match self.eir_sem.type_of_expr(expr).original.as_array(self.db) {
                    Some((element, _)) => code!(
                        "RepeatArray<",
                        self.cg.rust_type_to_cs(&element),
                        ">(",
                        val,
                        ", ",
                        // the lengths out of the range of `int` of the impls for arrays (`hex`)
                        if self.cg.int_sizes { "unchecked(" } else { "(" },
                        len,
                        "))"
                    ),
                    None => self.unsupported(
                        "r2cs_unsupported_array_repeat",
                        "an array repeat expression of a type that is not an array",
                        self.eir_sem.location(expr),
                    ),
                }
            }
            eir::Expr::ArrayElementListExpr(elem_list) => {
                let Some((element, _len)) =
                    self.eir_sem.type_of_expr(expr).original.as_array(self.db)
                else {
                    panic!("");
                };
                let cg = self.cg;
                let parts = elem_list.elements().map(|e| self.emit_coerced_expr(e, "element"));
                code!(
                    "new ",
                    cg.rust_type_to_cs(&element),
                    "[] { ",
                    join(parts, ", "),
                    " }"
                )
            }
            eir::Expr::ClosureExpr(closure) => {
                let param_names = closure.param_list().params().enumerate();
                // C# takes the types of all the parameters or of none
                let typed = param_names.clone().any(|(_, p)| p.with_ty());
                let params: Vec<String> = (param_names.clone())
                    .map(|(i, p)| {
                        if let eir::Pat::IdentPat(ident_pat) = p.pat()
                            && let Some(binding) = self.eir_sem.binding_of(ident_pat)
                        {
                            if typed {
                                let t = self.rust_type_to_cs(&self.eir_sem.binding_ty(binding));
                                format!("{t} {}", self.alloc_binding(binding))
                            } else {
                                self.alloc_binding(binding)
                            }
                        } else if typed
                            && let Some(ty) = self.eir_sem.type_of_pat(&p.pat())
                        {
                            format!("{} __cp{}", self.rust_type_to_cs(&ty.original()), i)
                        } else {
                            format!("__cp{}", i)
                        }
                    })
                    .collect();

                let mut body_block = Code::new();
                for (i, p) in param_names.clone() {
                    if let eir::Pat::IdentPat(ident_pat) = p.pat()
                        && let Some(_) = self.eir_sem.binding_of(ident_pat)
                    {
                    } else {
                        self.emit_let_stmt(
                            &mut body_block,
                            p.pat(),
                            code!(&format!("__cp{}", i)),
                            Self::emit_unreachable,
                        );
                    }
                }

                let output = if let Some(type_of_expr) = self.eir_sem.type_of_expr_opt(expr) {
                    let type_of_expr = type_of_expr.adjusted();
                    assert!(type_of_expr.impls_fnonce(self.db));
                    type_of_expr
                        .normalize_assoc(
                            self.db,
                            &[],
                            self.lang_items.FnOnceOutput().unwrap(),
                        )
                        .expect("No output for fn")
                } else {
                    // arbitary type
                    self.cg.lang_items.Result().unwrap().ty(self.db)
                };
                // the FnOnce::Output projection may stay unnormalized: ask the closure signature
                let output = (self.eir_sem.type_of_expr_opt(expr))
                    .and_then(|t| t.original().as_callable(self.db))
                    .map(|c| c.return_type(self.db))
                    .unwrap_or(output);
                // an async closure (`async |x| { .. }`) returns the future of its body, as an async
                // block does
                if closure.async_token() {
                    let inner = output.clone().future_output(self.db).unwrap_or(output);
                    let inner_cs = self.rust_type_to_cs(&inner);
                    {
                        let _scope = self.new_ctx(CodeContext {
                            is_async: true,
                            returning: inner,
                            returns_by_exception: false,
                            returns_unit_value: false,
                            try_pattern: false,
                        });
                        if let eir::Expr::BlockExpr(block) = closure.body()
                            && block.modifier().is_none()
                        {
                            self.emit_returning_block(&mut body_block, block);
                        } else {
                            let body_str = self.emit_expr_str_ast(closure.body());
                            body_block.w("return ").w(body_str).wln(";");
                        }
                    }
                    return code!(
                        "(",
                        join(params, ", "),
                        ") => RustTask.New<",
                        inner_cs,
                        ">(async () => {\n",
                        indent,
                        body_block,
                        dedent,
                        "})"
                    );
                }
                let output_is_unit = output.is_unit();
                let _scope = self.new_ctx(CodeContext {
                    is_async: false,
                    returning: output,
                    returns_by_exception: false,
                    returns_unit_value: false,
                            try_pattern: false,
                });

                let mut expression_body = None;
                if let eir::Expr::BlockExpr(block) = closure.body()
                    && block.modifier().is_none()
                {
                    self.emit_block_contents(
                        &mut body_block,
                        block.statements(),
                        block.tail_expr(),
                        ExprGenOption::default(),
                    );
                } else if output_is_unit {
                    // `() => (a += x)` is not a valid statement lambda: emit the body as a statement
                    self.emit_block_contents(
                        &mut body_block,
                        [],
                        Some(closure.body()),
                        ExprGenOption::default(),
                    );
                } else {
                    let body_str = self.emit_expr_str_ast(closure.body());
                    if body_block.is_empty() && !self.ctx.borrow().returns_by_exception {
                        expression_body = Some(body_str);
                    } else {
                        body_block.w("return ").w(body_str).wln(";");
                    }
                }
                if let Some(body_str) = expression_body {
                    code!("(", join(params, ", "), ") => ", body_str)
                } else {
                    let body_block = self.catch_returns_by_exception(body_block);
                    code!(
                        "(",
                        join(params, ", "),
                        ") => {\n",
                        indent,
                        body_block,
                        dedent,
                        "}"
                    )
                }
            }
            eir::Expr::ReturnExpr(return_expr) => {
                let val = return_expr
                    .expr()
                    .map(|e| {
                        self.emit_adjusted(
                            self.emit_expr_str_ast(e),
                            self.eir_sem.type_of_expr(e),
                            || "return".to_string(),
                        )
                    })
                    .unwrap_or_else(|| "default(global::System.ValueTuple)".into());
                // C# cannot return from an expression: the body catches it
                // (see `catch_returns_by_exception`)
                // TODO(perf): an exception per return is slow. To be replaced in a later
                //  performance pass (e.g. IL post-processing turning it into a jump).
                self.ctx.borrow_mut().returns_by_exception = true;
                code!(
                    "/* return-expr */ throw r2CsRuntime.Helpers.Returns<",
                    self.return_exception_type_cs(),
                    ">(",
                    val,
                    ")"
                )
            }
            eir::Expr::LetExpr(let_expr)
                if let Some(call) = self.try_pattern_condition(&let_expr.expr(), &let_expr.pat()) =>
            {
                call
            }
            eir::Expr::LetExpr(let_expr) => {
                let val = self.emit_expr_str_ast(let_expr.expr());
                let pattern_cs = self.emit_pattern_ast(let_expr.pat());
                code!("(", val, " is ", pattern_cs, ")")
            }
            eir::Expr::MatchExpr(match_expr) => {
                let arms = match_expr.match_arm_list();
                let match_expr = match_expr.expr();
                let scrutinee = self.emit_expr_str_ast(match_expr);

                let mut out = Code::new();

                // parenthesized as a whole: `x switch { .. }.m()` would apply `.m()` to an arm
                out.w("((").w(scrutinee).wln(") switch {");
                out.indent();

                for arm in arms.arms() {
                    if !self.check_cfg(arm) {
                        continue;
                    }
                    // Emit pattern check
                    let pat_cs = self.emit_pattern_ast(arm.pat());

                    out.w("").w(pat_cs).w(" ");
                    if let Some(guard) = arm.guard() {
                        out.w("when ");
                        out.w(self.emit_expr_str_ast(guard));
                    }
                    out.w("=> ").w(self.emit_expr_str_ast(arm.expr())).wln(",");
                }
                out.dedent();

                out.w("})");

                out
            }
            eir::Expr::BreakExpr(_) => self.unsupported(
                "r2cs_unsupported_break_expr",
                "a break in an expression",
                self.eir_sem.location(expr),
            ),
            eir::Expr::ContinueExpr(_) => self.unsupported(
                "r2cs_unsupported_continue_expr",
                "a continue in an expression",
                self.eir_sem.location(expr),
            ),
            eir::Expr::UnderscoreExpr(_) => "_".into(),
            eir::Expr::LoopExpr(_) | eir::Expr::ForExpr(_) | eir::Expr::WhileExpr(_) => self
                .unsupported(
                    "r2cs_unsupported_loop_expr",
                    "a loop in an expression",
                    self.eir_sem.location(expr),
                ),
            eir::Expr::FormatArgsExpr(args) => {
                // TODO(perf): `write!(f, ..)` builds a string, and a String per hole, before
                //  writing to the formatter. An interpolated string handler writing the holes to
                //  the formatter (like `fmt::Arguments`) would not.
                let mut result = if args.handler() {
                    code!(r##"$""##)
                } else {
                    code!(r##"($""##)
                };

                for segment in args.segments() {
                    match segment {
                        eir::FormatArgsSegment::Literal(literal) => {
                            write!(result, "{}", escape_cs(literal));
                        }
                        eir::FormatArgsSegment::Braces(c) => write!(result, "{c}{c}"), // C# also uses '{' '}'
                        eir::FormatArgsSegment::Expr(expr) => {
                            result.w("{").w(self.emit_expr_str_ast(expr)).w("}");
                        }
                    }
                }

                result.w(if args.handler() { "\"" } else { "\")" });

                result
            }
            eir::Expr::TryExpr(try_expr) => {
                code!("Try(", self.emit_expr_str_ast(try_expr.expr()), ")")
            }
            eir::Expr::VecRepeatExpr(repeat) => {
                let val = self.emit_expr_str_ast(repeat.initializer());
                let len = self.emit_expr_str_ast(repeat.repeat());
                code!("new object[", len, "] /* fill ", val, "*/")
            }
            eir::Expr::VecListExpr(elem_list) => {
                let Some((adt, generics)) =
                    self.eir_sem.type_of_expr(expr).original.as_adt_with_args()
                else {
                    panic!("");
                };
                assert_eq!(Some(adt), self.cg.lang_items.Vec().map(hir::Adt::Struct));
                let element = generics[0].as_ref().unwrap().clone();
                let cg = self.cg;
                if elem_list.elements().next().is_some() {
                    let parts = elem_list.elements().map(|e| self.emit_coerced_expr(e, "element"));
                    code!(
                        "NewVec<",
                        cg.rust_type_to_cs(&element),
                        ">(",
                        join(parts, ", "),
                        ")"
                    )
                } else {
                    code!("NewVec<", cg.rust_type_to_cs(&element), ">()")
                }
            }
            eir::Expr::PanicExpr(panic) if panic.kind() == eir::PanicKind::Thrown => {
                let error = self.eir_sem.type_of_expr(expr).original;
                let value = self.emit_expr_str_ast(panic.message());
                let (before, after) = self.cg.thrown_cs(&error);
                code!("throw ", before, value, after)
            }
            eir::Expr::ResultConvExpr(conv) if conv.kind() == eir::ResultConv::ParseUnsigned => {
                let result = self.eir_sem.synthetic(conv.result()).ty.unwrap();
                let (ok, _) = self.cg.result_args(&result).unwrap();
                code!(
                    "VrcGetVpm.crt_Core.mod_Num.m_OkParse",
                    self.cg.unsigned_parse_name(&ok).unwrap(),
                    "(",
                    self.emit_expr_str_ast(conv.expr()),
                    ")"
                )
            }
            eir::Expr::ResultConvExpr(conv) if conv.kind() == eir::ResultConv::OkVariant => {
                // `W.m_TryFrom(x)` to `W.m_OkTryFrom(x)`: the callee is the first of that name
                let call = self.emit_expr_str_ast(conv.expr());
                let eir::Expr::CallExpr(call_expr) = conv.expr() else { unreachable!() };
                let eir::Expr::PathExpr(path) = call_expr.expr() else { unreachable!() };
                let Some(PathResolution::Def(ModuleDef::Function(f))) = self.eir_sem.resolve_path(path.path())
                else {
                    unreachable!()
                };
                let name = self.cg.function_name(f);
                let ok_name = name.replacen("m_", "m_Ok", 1);
                code!(call.as_str().replacen(&format!(".{name}"), &format!(".{ok_name}"), 1))
            }
            eir::Expr::ResultConvExpr(conv) => {
                let result = self.eir_sem.synthetic(conv.result()).ty.unwrap();
                let (ok, error) = self.cg.result_args(&result).unwrap();
                let function = match conv.kind() {
                    eir::ResultConv::Unwrap => "OrThrow",
                    eir::ResultConv::CatchTask => "CatchTask",
                    eir::ResultConv::UnwrapTask => "UnwrapTask",
                    eir::ResultConv::ParseUnsigned | eir::ResultConv::OkVariant => unreachable!(),
                };
                code!(
                    "r2CsRuntime.TryHelper.",
                    function,
                    "<",
                    self.rust_type_to_cs(&ok),
                    ", ",
                    self.rust_type_to_cs(&error),
                    ">(",
                    self.emit_expr_str_ast(conv.expr()),
                    ")"
                )
            }
            // where `HoistStatementForms` cannot move it before the statement (the right of `&&`)
            eir::Expr::TryCatchExpr(try_catch)
                if let Some(info) = self.eir_sem.type_of_expr_opt(expr) =>
            {
                let mut body = Code::new();
                self.emit_try_catch(&mut body, try_catch, |out, block| self.emit_block_with_return(out, block));
                self.statements_as_expr(&info.original, body)
            }
            // (its type is unknown)
            eir::Expr::TryCatchExpr(_) => self.unsupported(
                "r2cs_unsupported_result_in_expression",
                "a call whose error is caught, in a conditionally evaluated part of an expression",
                self.eir_sem.location(expr),
            ),
            eir::Expr::PanicExpr(panic) if panic.kind() == eir::PanicKind::Unwrap => {
                let error = self.eir_sem.type_of_expr(expr).original;
                let debug = self.cg.lang_items.Debug().expect("Debug lang item");
                code!(
                    "throw r2CsRuntime.TryHelper.UnwrapFailed<",
                    self.rust_type_to_cs(&error),
                    ", ",
                    self.cg.witness_cs(&WitnessGoal::new(debug, vec![error.clone()])),
                    ">(",
                    self.emit_expr_str_ast(panic.message()),
                    ")"
                )
            }
            eir::Expr::PanicExpr(panic) => code!(
                "throw new PanicException(",
                self.emit_expr_str_ast(panic.message()),
                ")"
            ),
            eir::Expr::RawCodeExpr(raw_cod) => raw_cod.code().clone(),
            eir::Expr::DropTrackExpr(track) => self.emit_drop_track(track),
            eir::Expr::DropMoveExpr(drop_move) => self.emit_drop_move(drop_move),
            // a Pin<&mut T> is the T itself
            eir::Expr::PinExpr(pin) => self.emit_expr_str_ast(pin.expr()),
            eir::Expr::DropCloseExpr(close) => self.emit_drop_close(close),
            eir::Expr::DropDeclExpr(decl) => self.emit_drop_decl(decl),
            eir::Expr::MacroStmts(_) => panic!("Unexpected macro stmts"),
        }
    }

    /// The path of a function that throws, as a value that returns the `Result`.
    fn emit_throwing_function_value(
        &self,
        f: hir::Function,
        args: Vec<hir::Type<'db>>,
        expr: &eir::Expr,
    ) -> Code {
        let callable = (self.eir_sem.type_of_expr_opt(expr)).and_then(|info| info.original.as_callable(self.db));
        let returned = callable.map(|callable| callable.return_type(self.db));
        let is_task = returned.as_ref().is_some_and(|ty| self.cg.ok_type(ty).is_none());
        let result = match is_task {
            true => returned.and_then(|ty| ty.future_output(self.db)),
            false => returned,
        };
        let Some((ok, error)) = result.and_then(|result| self.cg.result_args(&result)) else {
            return self.unsupported(
                "r2cs_unsupported_path",
                "a function returning a `Result` whose types are unknown, as a value",
                self.eir_sem.location(expr),
            );
        };
        let returns_void = ok.is_unit() && !is_task && !self.cg.returns_unit_value(f);
        let type_args = format!("<{}, {}>", self.rust_type_to_cs(&ok), self.rust_type_to_cs(&error));
        let num_params = f.num_params(self.db);
        let call = self.emit_call_expr(
            self.resolve_function(f, args),
            (0..num_params).map(|i| fcode!("_p_{i}")),
        );
        let caught = match (is_task, returns_void) {
            (true, _) => code!("r2CsRuntime.TryHelper.CatchTask", type_args, "(", call, ")"),
            (false, true) => code!(
                "r2CsRuntime.TryHelper.Catch", type_args, "(() => { ", call,
                "; return default(global::System.ValueTuple); })"
            ),
            (false, false) => code!("r2CsRuntime.TryHelper.Catch", type_args, "(() => ", call, ")"),
        };
        let params = (0..num_params).map(|i| format!("_p_{i}")).collect::<Vec<_>>().join(", ");
        code!("((", params, ") => ", caught, ")")
    }

    fn emit_if_expr_as_expr(&self, if_expr: &eir::IfExpr, expr: &eir::Expr) -> Code {
        match if_expr.else_branch() {
            Some(eir::ElseBranch::Block(else_block)) => {
                let cond = self.emit_expr_str_ast(if_expr.condition());
                let then_s = self.emit_simple_block_as_expr(if_expr.then_branch(), expr);
                let else_s = self.emit_simple_block_as_expr(else_block, expr);
                code!("(", cond, " ? ", then_s, " : ", else_s, ")")
            }
            Some(eir::ElseBranch::IfExpr(else_if)) => {
                let cond = self.emit_expr_str_ast(if_expr.condition());
                let then_s = self.emit_simple_block_as_expr(if_expr.then_branch(), expr);
                let else_s = self.emit_if_expr_as_expr(else_if, expr);
                code!("(", cond, " ? ", then_s, " : ", else_s, ")")
            }
            None => {
                let cond = self.emit_expr_str_ast(if_expr.condition());
                let then_s = self.emit_simple_block_as_expr(if_expr.then_branch(), expr);
                code!("(", cond, " ? ", then_s, " : ValueTuple)")
            }
        }
    }

    fn emit_simple_block_as_expr(&self, block_expr: &eir::BlockExpr, expr: &eir::Expr) -> Code {
        if block_expr.statements().count() == 0 {
            if let Some(t) = block_expr.tail_expr() {
                return self.emit_expr_str_ast(t);
            }
            return "default!".into();
        }
        let _ = expr;
        self.unsupported(
            "r2cs_unsupported_block_expr",
            "a block with statements in an expression",
            self.eir_sem.location(block_expr),
        )
    }

    /// The block in the lambda of [`Self::statements_as_expr`], which returns its value.
    fn emit_block_with_return(&self, out: &mut Code, block: &eir::BlockExpr) -> EmittedExprInfo {
        let info = self.emit_block_contents(out, block.statements(), None, ExprGenOption::default());
        match block.tail_expr() {
            Some(eir::Expr::TryCatchExpr(try_catch)) => {
                self.emit_try_catch(out, try_catch, |out, block| self.emit_block_with_return(out, block))
            }
            Some(tail @ (eir::Expr::PanicExpr(_) | eir::Expr::ReturnExpr(_))) => {
                self.emit_expr_as_stmt_ast(out, tail, ExprGenOption::default())
            }
            Some(tail) => {
                out.w("return ").w(self.emit_expr_str_ast(tail)).wln(";");
                EmittedExprInfo::diverging()
            }
            None => info,
        }
    }

    /// The statements that return the value, where C# has only an expression.
    fn statements_as_expr(&self, ty: &Type<'db>, body: Code) -> Code {
        let ty = self.rust_type_to_cs(ty);
        let (before, after) = match self.is_async() {
            true => (format!("(await r2CsRuntime.RustTask.New<{ty}>(async () => {{\n"), "}))"),
            false => (format!("r2CsRuntime.TryHelper.Eval<{ty}>(() => {{\n"), "})"),
        };
        code!(before, indent, body, dedent, after)
    }

    fn emit_returning_block(&self, out: &mut Code, block_expr: &eir::BlockExpr) {
        let statements = block_expr.statements();
        let tail = block_expr.tail_expr();
        let emit_info = self.emit_block_contents(out, statements, tail, ExprGenOption::default());
        if !emit_info.diverging && !self.returning_type().is_unit() {
            let id = self.unsupported(
                "r2cs_unsupported_missing_return",
                "the C# body of this function does not return its value",
                self.eir_sem.location(block_expr),
            );
            out.wln(code!(id, ";"));
        }
        if self.returning_type().is_unit()
            && (self.is_async() || self.ctx.borrow().returns_unit_value)
            && !emit_info.diverging
        {
            out.wln("return default;");
        }
    }

    fn emit_literal_ast(&self, lit: &eir::Literal) -> Code {
        match &lit.kind() {
            eir::LiteralKind::Bool(b) => b.to_string().into(),
            eir::LiteralKind::IntNumber(v) => v.value().unwrap().to_string().into(),
            eir::LiteralKind::FloatNumber(v) => v.value_string().into(),
            eir::LiteralKind::Char(c) => match c.value().unwrap() {
                '\t' => fcode!(r#"((Rune)'\t')"#),
                '\r' => fcode!(r#"((Rune)'\r')"#),
                '\n' => fcode!(r#"((Rune)'\n')"#),
                c @ ('\\' | '\'' | '\"') => fcode!(r#"((Rune)'\{c}')"#),
                c @ ('\x20'..='\x7e') => fcode!(r#"((Rune)'{c}')"#),
                c @ ('\0'..='\u{ffff}') => fcode!(r#"((Rune)'\u{:04x}')"#, c as u32),
                // outside the BMP: not a C# char
                c => fcode!("Rune.Of(0x{:x})", c as u32),
            },
            eir::LiteralKind::String(s) => {
                code!("\"", escape_cs(&s.value().unwrap()), "\"")
            }
            eir::LiteralKind::Byte(b) => b.value().unwrap().to_string().into(),
            eir::LiteralKind::ByteString(b) => {
                let bytes = b.value().unwrap();
                let bytes = bytes.iter().map(u8::to_string).collect::<Vec<_>>().join(", ");
                fcode!("new byte[] {{ {bytes} }}")
            }
            eir::LiteralKind::CString(_) => self.unsupported(
                "r2cs_unsupported_c_string",
                "a C string literal",
                self.eir_sem.location(lit),
            ),
        }
    }

    /// Indices of the arguments passed to IntoIterator parameters that C# holds as an iterator
    /// (`IEnumerator`). Rust's IntoIterator has only `into_iter`, so the caller calls it instead.
    fn into_iterator_args(&self, f: hir::Function, call_expr: &eir::CallExpr) -> Vec<usize> {
        let db = self.db;
        let self_offset = usize::from(f.has_self_param(db));
        let iterator = self.lang_items.Iterator();
        let args = call_expr.arg_list().args().into_iter().collect::<Vec<_>>();
        (f.params_without_self(db).iter().enumerate())
            .filter(|(_, param)| self.cg.is_arg_only_into_iterator(param.ty()))
            .map(|(i, _)| i + self_offset)
            .filter(|&i| {
                // an iterator, or an IntoIterator parameter of ours, already is the iterator
                let Some(ty) = (args.get(i)).and_then(|a| self.eir_sem.type_of_expr_opt(a)) else {
                    return true;
                };
                let ty = ty.adjusted();
                !(iterator.is_some_and(|iterator| ty.impls_trait(db, iterator, &[]))
                    || self.cg.is_arg_only_into_iterator(&ty))
            })
            .collect()
    }

    /// The conversions of the arguments of other types given to fixed type parameters (see
    /// `fixed`), by their indices: the C# before and after the argument.
    fn fixed_conversions(
        &self,
        f: hir::Function,
        call_expr: &eir::CallExpr,
        expr: &eir::Expr,
    ) -> std::collections::HashMap<usize, (String, String)> {
        let db = self.db;
        let self_offset = usize::from(f.has_self_param(db));
        let args = call_expr.arg_list().args().into_iter().collect::<Vec<_>>();
        let mut conversions = std::collections::HashMap::new();
        for (i, param) in f.params_without_self(db).iter().enumerate() {
            let declared = Self::strip_references(param.ty().clone());
            let Some(fixed) = declared.as_type_param(db).and_then(|p| self.cg.fixed_type_of_param(p)) else {
                continue;
            };
            let Some(arg) = args.get(i + self_offset).and_then(|a| self.eir_sem.type_of_expr_opt(a)) else {
                continue;
            };
            match self.cg.fixed_conversion(&arg.adjusted(), &fixed) {
                None => {}
                Some(Ok(template)) => {
                    let (before, after) = template.split_once("{}").unwrap_or((&template, ""));
                    conversions.insert(i + self_offset, (format!("({before}"), format!("{after})")));
                }
                Some(Err(message)) => {
                    diagnostics::error("r2cs_unsupported_fixed_argument", &message, self.eir_sem.location(expr));
                    conversions.insert(i + self_offset, ("r2cs_unsupported_fixed_argument(".into(), ")".into()));
                }
            }
        }
        conversions
    }

    fn strip_references(mut ty: Type<'db>) -> Type<'db> {
        while let Some((inner, _)) = ty.as_reference() {
            ty = inner;
        }
        ty
    }

    /// A hole of a format string (`{x}` / `{x:?}`), as a C# string: the `Display` / `Debug`
    /// witness of the type writes the value (`FmtHelper.Display<T, W>(x)`), but a string is its
    /// `Display`.
    fn emit_format_hole(&self, builtin: &eir::BuiltinItem, arg: &eir::Expr) -> Code {
        let ty = match self.eir_sem.type_of_expr_opt(arg) {
            Some(info) => info.adjusted(),
            // an implicit capture (`{name}`) is a synthetic path without the type of an expression
            None => match arg {
                eir::Expr::PathExpr(path_expr) => match self.eir_sem.resolve_path_with_subst(path_expr.path()) {
                    Some((hir::PathResolution::Local(local), _)) => local.ty(self.db),
                    Some((hir::PathResolution::Def(hir::ModuleDef::Const(c)), _)) => c.ty(self.db),
                    Some((hir::PathResolution::Def(hir::ModuleDef::Static(s)), _)) => s.ty(self.db),
                    _ => self.eir_sem.type_of_expr(arg).adjusted(),
                },
                _ => self.eir_sem.type_of_expr(arg).adjusted(),
            },
        };
        let ty = Self::strip_references(ty);
        let value = self.emit_expr_str_ast(arg);
        let (trait_, helper) = match builtin {
            eir::BuiltinItem::DisplayStr => (self.cg.lang_items.Display(), "Display"),
            eir::BuiltinItem::DebugStr => (self.cg.lang_items.Debug(), "Debug"),
        };
        if helper == "Display" && self.is_cs_string(&ty) {
            return value;
        }
        // the digits of an unsigned integer do not depend on the culture
        if helper == "Display"
            && ty.as_builtin().is_some_and(|b| b.is_uint() && b.name().as_str() != "u128")
        {
            return code!("(", value, ").ToString()");
        }
        let goal = WitnessGoal::new(trait_.expect("Display / Debug lang item"), vec![ty.clone()]);
        let witness = self.cg.witness_cs(&goal);
        if witness.starts_with(crate::codegen::witness::TO_STRING_WITNESS) {
            return code!("(", value, ").ToString()");
        }
        code!(
            "r2CsRuntime.FmtHelper.",
            helper,
            "<",
            self.rust_type_to_cs(&ty),
            ", ",
            witness,
            ">(",
            value,
            ")"
        )
    }

    /// The C# expression to access the static members (trait functions without `self`) of the
    /// type.
    ///
    /// An array type is `T[]` in C#, which cannot be followed by `.`. The functions of the traits
    /// over arrays are called on their witnesses (`Impl_.._for_Array_3_T`), so nothing comes here.
    fn static_access_cs(&self, ty: &Type<'db>) -> String {
        if ty.as_array(self.db).is_some() || ty.as_array_unsized(self.db).is_some() {
            diagnostics::error(
                "r2cs_unsupported_array_type_static_access",
                "static access to an array type",
                format_args!("{ty:?}"),
            );
            "r2cs_unsupported_array_type_static_access".to_string()
        } else {
            self.rust_type_to_cs_options(ty, CsTypeOption::static_access())
        }
    }

    /// `into_iter` of `impl IntoIterator for &T` (`&mut T`) of an ADT that also has `impl
    /// IntoIterator for T`: the C# class has only the `m_IntoIter` of the latter (references are
    /// erased), so the call is to `iter()` (`iter_mut()`), which the impl for the reference
    /// returns by convention.
    fn ref_into_iter_method(&self, f: hir::Function) -> Option<&'static str> {
        let db = self.db;
        let hir::ItemContainer::Impl(impl_) = hir::HasContainer::container(&f, db) else {
            return None;
        };
        let into_iterator = self.cg.lang_items.IntoIterator()?;
        if impl_.trait_(db) != Some(into_iterator) || f.name(db).as_str() != "into_iter" {
            return None;
        }
        let (inner, mutability) = impl_.self_ty(db).as_reference()?;
        inner.as_adt()?;
        if !inner.impls_trait(db, into_iterator, &[]) {
            return None;
        }
        Some(match mutability {
            hir::Mutability::Shared => "m_Iter",
            hir::Mutability::Mut => "m_IterMut",
        })
    }

    /// For `a[i]` of a slice or a `Vec` by a `usize` with `--cs-lists`: the element type, and
    /// whether the base is a slice (a read-only interface in C#) rather than a `Vec`.
    fn list_element_to_index(&self, index_expr: &eir::IndexExpr) -> Option<(hir::Type<'db>, bool)> {
        if !self.cg.cs_lists || !self.eir_sem.type_of_expr(index_expr.index()).adjusted().as_builtin().is_some_and(|b| b.name().as_str() == "usize") {
            return None;
        }
        let base = Self::strip_references(self.eir_sem.type_of_expr(index_expr.base()).adjusted());
        if let Some(element) = base.as_slice() {
            return Some((element, true));
        }
        let (adt, generics) = base.as_adt_with_args()?;
        self.cg.is_vec(adt)
            .then(|| Some((generics.first()?.clone()?, false)))?
    }

    /// Whether the contents of the C# object of the type can be replaced (`set` / `replace`), for
    /// `*r = v` and `mem::replace(r, v)` through a reference: enums (union wrappers), and `Vec`
    /// (hand-written).
    fn is_replaceable_in_place(&self, ty: &hir::Type<'db>) -> bool {
        let lang_items = &self.cg.lang_items;
        // an `r2cs_immutable` value is shared by its clones
        if ty.as_adt().is_some_and(|adt| crate::codegen::item_exclusion::is_immutable(adt, self.db)) {
            return false;
        }
        // a C# enum is a value type: its reference is not the place
        matches!(ty.as_adt(), Some(adt @ hir::Adt::Enum(_)) if !crate::codegen::item_exclusion::is_cs_enum(adt, self.db))
            || ty.as_adt().is_some_and(|adt| lang_items.Vec().map(hir::Adt::from) == Some(adt))
    }

    /// The number of leading arguments of `mem::replace` / `take` / `swap` that are places to
    /// replace, passed by C# `ref`.
    fn mem_place_args(&self, f: hir::Function) -> usize {
        let li = &self.cg.lang_items;
        if Some(f) == li.mem_swap() {
            2
        } else if Some(f) == li.mem_replace() || Some(f) == li.mem_take() {
            1
        } else {
            0
        }
    }

    /// `&mut place` → `ref place`. A `&mut` that is not a `&mut place` expression refers an
    /// object, not a place: replacing through it is not supported.
    fn emit_mem_place_arg(&self, arg: &eir::Expr) -> Code {
        if let eir::Expr::RefExpr(ref_expr) = arg {
            let code = code!("ref ", self.emit_expr_str_ast(ref_expr.expr()));
            self.check_immutable_borrow(ref_expr.expr(), arg, code)
        } else {
            diagnostics::error(
                "r2cs_unsupported_replace_through_reference",
                "mem::replace / take / swap through a reference variable is not supported",
                self.eir_sem.location(arg),
            );
            code!("ref r2cs_unsupported_replace_through_reference")
        }
    }

    fn emit_call_expr(
        &self,
        function: ResolvedFunction<'db>,
        mut args: impl Iterator<Item = Code>,
    ) -> Code {
        fn code_solver<'a>(args: &'a [Code]) -> impl Fn(&'a ArgSource) -> &'a Code {
            |source| match *source {
                ArgSource::Source(i) => &args[i],
                ArgSource::CustomExpr(ref e) => e,
            }
        }

        match function {
            ResolvedFunction::Static {
                self_ty,
                trait_: _,
                function_name,
                generic_sources,
                generic_args: generics,
                args_map,
            } => {
                let delegates = self.cg.delegate_args(&generic_sources);
                let mut path = self.static_access_cs(&self_ty);
                path.push('.');
                path.push_str(&function_name);
                path = generic_args(
                    path,
                    self.map_cs_type_param_source(&generic_sources, &generics),
                );
                match args_map {
                    None => {
                        code!(path, "(", join(args.chain(delegates.into_iter().map(Code::from)), ", "), ")")
                    }
                    Some(map) => {
                        let args = args.collect::<Vec<_>>();
                        code!(
                            path,
                            "(",
                            join(map.iter().map(code_solver(&args)).cloned().chain(delegates.into_iter().map(Code::from)), ", "),
                            ")"
                        )
                    }
                }
            }
            ResolvedFunction::Method {
                trait_,
                function_name,
                generic_sources,
                generic_args: generics,
                explicit_generics,
                args_map,
            } => {
                let delegates = self.cg.delegate_args(&generic_sources).into_iter().map(Code::from);
                let reference = if explicit_generics || matches!(
                    function_name.as_str(),
                    "m_VisitStr"
                        | "m_VisitBorrowedStr"
                        | "m_VisitString"
                        | "m_VisitBool"
                        | "m_VisitI8"
                        | "m_VisitI16"
                        | "m_VisitI32"
                        | "m_VisitI64"
                        | "m_VisitI128"
                        | "m_VisitU8"
                        | "m_VisitU16"
                        | "m_VisitU32"
                        | "m_VisitU64"
                        | "m_VisitU128"
                        | "m_VisitF32"
                        | "m_VisitF64"
                        | "m_VisitChar"
                        | "m_VisitBytes"
                        | "m_VisitBorrowedBytes"
                        | "m_VisitByteBuf"
                        | "m_VisitNone"
                        | "m_VisitUnit"
                        | "m_VisitSome"
                        | "m_VisitNewtypeStruct"
                        | "m_VisitSeq"
                        | "m_VisitMap"
                        | "m_VisitEnum"
                    // ***Access methods
                        | "m_NextKey"
                        | "m_NextElement"
                    // Visitor Wrappers
                        | "m_NewMapKeyDeserializer"
                        | "m_NewDedupForwarderVisitor"
                ) {
                    generic_args(
                        function_name,
                        self.map_cs_type_param_source(&generic_sources, &generics),
                    )
                } else {
                    function_name
                };

                // a range (a C# `Range<T>`, which is not an `IEnumerator`) is the receiver of an
                // `Iterator` method (or of a trait over `Iterator`, such as `Itertools`)
                let range_iterator = trait_.as_ref().is_some_and(|(t, args)| {
                    self.cg.lang_items.Iterator().is_some_and(|iterator| {
                        *t == iterator || t.all_supertraits(self.db).contains(&iterator)
                    }) && args.first().and_then(|self_ty| self_ty.as_adt()).is_some_and(|adt| {
                        self.cg.crate_cs_name(adt.krate(self.db)) == "crt_Core"
                            && matches!(
                                adt.name(self.db).as_str(),
                                "Range" | "RangeInclusive" | "RangeFrom"
                            )
                    })
                });
                match args_map {
                    None if range_iterator => {
                        let receiver = args.next().unwrap();
                        code!(receiver, ".GetEnumerator().", reference, "(", join(args.chain(delegates), ", "), ")")
                    }
                    None => {
                        let receiver = args.next().unwrap();
                        code!(receiver, ".", reference, "(", join(args.chain(delegates), ", "), ")")
                    }
                    Some((self_i, map)) => {
                        let args = args.collect::<Vec<_>>();
                        code!(
                            code_solver(&args)(&self_i),
                            ".",
                            reference,
                            "(",
                            join(map.iter().map(code_solver(&args)).cloned().chain(delegates), ", "),
                            ")"
                        )
                    }
                }
            }
            ResolvedFunction::ModuleFunction {
                function_path,
                generic_sources,
                generic_args: generics,
                args_map,
                ..
            } => {
                let delegates = self.cg.delegate_args(&generic_sources).into_iter().map(Code::from);
                let path = generic_args(
                    function_path,
                    self.map_cs_type_param_source(&generic_sources, &generics),
                );
                match args_map {
                    None => {
                        code!(path, "(", join(args.chain(delegates), ", "), ")")
                    }
                    Some(map) => {
                        let args = args.collect::<Vec<_>>();
                        code!(
                            path,
                            "(",
                            join(map.iter().map(code_solver(&args)).cloned().chain(delegates), ", "),
                            ")"
                        )
                    }
                }
            }
            ResolvedFunction::Witness {
                witness,
                function_name,
                generic_sources,
                generic_args: generics,
            } => {
                let delegates = self.cg.delegate_args(&generic_sources).into_iter().map(Code::from);
                let reference = generic_args(
                    function_name,
                    self.map_cs_type_param_source(&generic_sources, &generics),
                );
                code!(witness, ".", reference, "(", join(args.chain(delegates), ", "), ")")
            }
            ResolvedFunction::Delegate { callee, delegates } => {
                let mut args = args.chain(delegates.into_iter().map(Code::from));
                if callee.starts_with('.') {
                    let receiver = args.next().expect("the deserializer");
                    code!(receiver, callee, "(", join(args, ", "), ")")
                } else {
                    code!(callee, "(", join(args, ", "), ")")
                }
            }
            ResolvedFunction::OmitCall { comment } => {
                let value = args.next().unwrap();
                code!(comment, "(", value, ")")
            }
        }
    }

    /// Emits an expression at a coercion site, such as `&String` to `&str` where `&str` is
    /// expected.
    fn emit_coerced_expr(&self, e: &eir::Expr, site: &'static str) -> Code {
        let code = self.emit_expr_str_ast(e);
        match self.eir_sem.type_of_expr_opt(e) {
            Some(ty) => self.emit_adjusted(code, ty, || site.to_string()),
            None => code,
        }
    }

    /// The value of `code` (of the type `original` of `receiver_type`) dereferenced to the
    /// `adjusted` type by the overloaded derefs of autoderef: each step through a `Deref` impl
    /// calls its witness (`default(W).m_Deref(x)`). References, and the types that are their
    /// target in C# (`Box`, `Rc`, `Arc`, `Cow`), need no call. Mutable derefs use `Deref` too, as
    /// the C# value is the same.
    fn emit_adjusted(
        &self,
        code: Code,
        receiver_type: hir::TypeInfo<'db>,
        reason: impl FnOnce() -> String,
    ) -> Code {
        let db = self.db;
        // references and `Box`es (the value itself in C#)
        let ref_removed = |ty: hir::Type<'db>| {
            std::iter::successors(Some(ty), |c| {
                c.as_reference().map(|x| x.0).or_else(|| {
                    c.as_adt_with_args().and_then(|(adt, args)| {
                        (Some(adt) == self.cg.lang_items.OwnedBox().map(From::from))
                            .then(|| { args }.remove(0))
                            .flatten()
                    })
                })
            })
            .last()
            .unwrap()
        };
        let Some(adjusted) = receiver_type.adjusted.clone() else { return code };
        // `!` (`panic!()`, `unimplemented!()`) is coerced to any type: the C# throws
        if receiver_type.original.is_never() {
            return code;
        }
        let target = ref_removed(adjusted.clone());
        let target_cs = self.cg.rust_type_to_cs(&target);
        let original = ref_removed(receiver_type.original.clone());
        if original == target
            || self.cg.rust_type_to_cs(&original) == target_cs
            || target.is_fn()
            || target.as_dyn_trait().is_some()
        {
            return code;
        }
        tracing::trace!(
            "adjusted type {original} to {adjusted} to {reason}",
            original = receiver_type.original.debug_display(db),
            adjusted = adjusted.debug_display(db),
            reason = reason(),
        );
        let deref_trait = self.cg.lang_items.Deref().expect("Deref");
        let mut code = code;
        let mut current = original;
        // the unsizing of an array to a slice (`&[T; N]` to `&[T]`), the last step
        let unsize = |current: &hir::Type<'db>, code: Code| {
            (current.is_array() && target.is_slice()).then(|| code!(code, ".m_Deref()"))
        };
        if let Some(code) = unsize(&current, code.clone()) {
            return code;
        }
        for next in current.clone().autoderef(db).skip(1).collect::<Vec<_>>() {
            let next = ref_removed(next);
            if self.cg.rust_type_to_cs(&current) != self.cg.rust_type_to_cs(&next) {
                let receiver = self.cg.witness_receiver_cs(&WitnessGoal::new(deref_trait, vec![current]), "m_Deref");
                code = code!(receiver, ".m_Deref(", code, ")");
            }
            if next == target || self.cg.rust_type_to_cs(&next) == target_cs {
                return code;
            }
            if let Some(code) = unsize(&next, code.clone()) {
                return code;
            }
            current = next;
        }
        self.unsupported(
            "r2cs_unsupported_deref",
            format!(
                "no deref of {} to {}",
                receiver_type.original.debug_display(db),
                adjusted.debug_display(db)
            ),
            "<unknown>",
        )
    }

    /// `return value;` of the `bool F(.., out T)` of `r2cs_try_pattern`.
    fn emit_try_pattern_return(&self, out: &mut Code, value: &eir::Expr) {
        let variant_of = |expr: &eir::Expr| {
            let eir::Expr::PathExpr(path) = expr else { return None };
            match self.eir_sem.resolve_path(path.path())? {
                PathResolution::Def(ModuleDef::EnumVariant(variant)) => Some(variant),
                _ => None,
            }
        };
        let lang = self.cg.lang_items;
        if variant_of(value).is_some_and(|v| Some(v) == lang.OptionNone()) {
            out.wln("r2cs_value = default!;").wln("return false;");
        } else if let eir::Expr::CallExpr(call) = value
            && variant_of(&call.expr()).is_some_and(|v| Some(v) == lang.OptionSome())
            && let [field] = call.arg_list().args().collect::<Vec<_>>()[..]
        {
            let field = self.emit_adjusted(
                self.emit_expr_str_ast(field),
                self.eir_sem.type_of_expr(field),
                || "return".to_string(),
            );
            out.w("r2cs_value = ").w(field).wln(";").wln("return true;");
        } else {
            let value = self.emit_expr_str_ast(value);
            out.w("return r2CsRuntime.TryHelper.Unwrap(").w(value).wln(", out r2cs_value);");
        }
    }

    /// `x is Some(name)` of a call of a function of `r2cs_try_pattern`: `F(.., out var name)`.
    fn try_pattern_condition(&self, expr: &eir::Expr, pat: &eir::Pat) -> Option<Code> {
        let eir::Pat::TupleStructPat(some) = pat else { return None };
        let PathResolution::Def(ModuleDef::EnumVariant(variant)) = self.eir_sem.resolve_pattern_path(some.path())? else {
            return None;
        };
        let [field] = some.fields().collect::<Vec<_>>()[..] else { return None };
        if Some(variant) != self.cg.lang_items.OptionSome()
            || !matches!(field, eir::Pat::IdentPat(_) | eir::Pat::WildcardPat(_))
        {
            return None;
        }
        // a callee of `r2cs_try_pattern` is checked before the bindings are allocated
        self.try_pattern_call(expr, "r2cs_out").is_some().then(|| {
            let binding = self.emit_pattern_ast(field);
            let binding = binding.as_str();
            self.try_pattern_call(expr, &format!("out {binding}")).unwrap()
        })
    }

    /// The call of a function of `r2cs_try_pattern` with `out` as its `out` argument.
    fn try_pattern_call(&self, expr: &eir::Expr, out: &str) -> Option<Code> {
        let eir::Expr::CallExpr(call) = expr else { return None };
        let eir::Expr::PathExpr(path) = call.expr() else { return None };
        let PathResolution::Def(ModuleDef::Function(f)) = self.eir_sem.resolve_path(path.path())? else {
            return None;
        };
        crate::codegen::item_exclusion::is_try_pattern(f, self.db)
            .then(|| self.emit_expr_str_ast(expr).append_argument(out))
    }

    /// Emit a pattern as a condition check against a scrutinee expression.
    /// A match of `Ok(a)` / `Err(b)` or `Some(a)` / `None` (in either order) whose sub-patterns are
    /// plain bindings or `_`, as `?` is lowered: `if (r2CsRuntime.TryHelper.Unwrap(x, out var a, out
    /// var b)) { .. } else { .. }`. A switch over the variants is about twice as large in IL.
    fn emit_unwrap_match(
        &self,
        out: &mut Code,
        match_expr: &eir::MatchExpr,
        option: ExprGenOption,
    ) -> Option<EmittedExprInfo> {
        let lang = self.cg.lang_items;
        let arms = match_expr.match_arm_list();
        let arms = arms.arms().filter(|arm| self.check_cfg(*arm)).collect::<Vec<_>>();
        let [first, second] = arms.as_slice() else {
            return None;
        };
        if first.guard().is_some() || second.guard().is_some() {
            return None;
        }
        // the variant of an arm and its field pattern (none for `None`)
        let arm_of = |pat: &eir::Pat| -> Option<(hir::EnumVariant, Option<eir::Pat>)> {
            let (path, field) = match pat {
                eir::Pat::TupleStructPat(pat) => {
                    let fields = pat.fields().collect::<Vec<_>>();
                    let [field] = fields.as_slice() else {
                        return None;
                    };
                    (pat.path(), Some(*field))
                }
                eir::Pat::PathPat(pat) => (pat.path(), None),
                // `None` is an ident pattern resolved to the variant
                eir::Pat::IdentPat(ident) => {
                    return match self.eir_sem.resolve_bind_pat_to_const(ident) {
                        Some(ModuleDef::EnumVariant(variant)) => Some((variant, None)),
                        _ => None,
                    };
                }
                _ => return None,
            };
            let Some(PathResolution::Def(ModuleDef::EnumVariant(variant))) =
                self.eir_sem.resolve_pattern_path(path)
            else {
                return None;
            };
            let plain = match field {
                None | Some(eir::Pat::WildcardPat(_)) => true,
                Some(eir::Pat::IdentPat(ident)) => {
                    ident.pat().is_none()
                        && self.eir_sem.resolve_bind_pat_to_const(ident).is_none()
                        && self.ref_mut_binding_violation(ident).is_none()
                }
                Some(_) => false,
            };
            plain.then(|| (variant, field.cloned()))
        };
        let (first_variant, first_field) = arm_of(first.pat())?;
        let (second_variant, second_field) = arm_of(second.pat())?;
        let is = |v: hir::EnumVariant, lang: Option<hir::EnumVariant>| Some(v) == lang;
        let (ok_first, has_err_field) = if is(first_variant, lang.ResultOk())
            && is(second_variant, lang.ResultErr())
        {
            (true, true)
        } else if is(first_variant, lang.ResultErr()) && is(second_variant, lang.ResultOk()) {
            (false, true)
        } else if is(first_variant, lang.OptionSome()) && is(second_variant, lang.OptionNone()) {
            (true, false)
        } else if is(first_variant, lang.OptionNone()) && is(second_variant, lang.OptionSome()) {
            (false, false)
        } else {
            return None;
        };
        let (ok_arm, ok_field, err_arm, err_field) = if ok_first {
            (first, first_field, second, second_field)
        } else {
            (second, second_field, first, first_field)
        };
        if ok_field.is_none() || has_err_field != err_field.is_some() {
            return None;
        }
        let out_arg = |field: &Option<eir::Pat>| match field {
            Some(eir::Pat::IdentPat(ident)) => {
                let binding = self.eir_sem.binding_of(ident).unwrap();
                code!("out var ", self.alloc_binding(binding))
            }
            _ => code!("out _"),
        };

        // `tmp = match e { Ok(v) => tmp = v, .. }` (made by `ExpandBlockExpr`, often from `?`):
        // `Unwrap(e, out tmp, ..)` writes the value to the variable, without `v` and the copy
        let direct_target = self.unwrap_match_direct_target(ok_arm, &ok_field);
        let ok_out = match &direct_target {
            Some(target) => code!("out ", target.clone()),
            None => out_arg(&ok_field),
        };
        let mut args = vec![ok_out];
        if has_err_field {
            args.push(out_arg(&err_field));
        }
        let args = args.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", ");
        let condition = match self.try_pattern_call(&match_expr.expr(), &args) {
            Some(call) if !has_err_field => call,
            _ => {
                let scrutinee = self.emit_expr_str_ast(match_expr.expr());
                code!("r2CsRuntime.TryHelper.Unwrap(", scrutinee, ", ", args, ")")
            }
        };
        if direct_target.is_some() {
            out.w("if (!").w(condition).wln(") {");
            out.indent();
            let result = match err_arm.expr() {
                eir::Expr::BlockExpr(block) if block.modifier().is_none() => {
                    self.emit_simple_block_as_stmt(out, block, option.clone())
                }
                arm_expr => self.emit_expr_as_stmt_ast(out, arm_expr, option.clone()),
            };
            out.dedent();
            out.wln("}");
            // the value is assigned when the error arm does not leave
            return Some(EmittedExprInfo::non_diverging() & result);
        }
        out.w("if (").w(condition).wln(") {");
        let mut arm_body = |out: &mut Code, arm: &eir::MatchArm| {
            out.indent();
            let result = match arm.expr() {
                eir::Expr::BlockExpr(block) if block.modifier().is_none() => {
                    self.emit_simple_block_as_stmt(out, block, option.clone())
                }
                arm_expr => self.emit_expr_as_stmt_ast(out, arm_expr, option.clone()),
            };
            out.dedent();
            result
        };
        let mut result = arm_body(out, ok_arm);
        out.wln("} else {");
        result &= arm_body(out, err_arm);
        out.wln("}");
        Some(result)
    }

    /// The C# variable to give to `Unwrap` as the `out` argument of the value, when the arm of
    /// the value only assigns its binding to a local variable of the same C# type (`tmp = v`).
    fn unwrap_match_direct_target(
        &self,
        ok_arm: &eir::MatchArm,
        ok_field: &Option<eir::Pat>,
    ) -> Option<String> {
        let Some(eir::Pat::IdentPat(ident)) = ok_field else { return None };
        let value_binding = self.eir_sem.binding_of(ident)?;
        let is_value = |expr: &eir::Expr| {
            matches!(expr, eir::Expr::PathExpr(path)
                if self.eir_sem.resolve_path_binding(path.path()) == Some(value_binding))
        };
        // `x?;`: the value is discarded
        if is_value(ok_arm.expr()) {
            return Some("_".into());
        }
        let eir::Expr::BinExpr(assign) = ok_arm.expr() else { return None };
        if assign.op_kind() == (BinaryOp::Assignment { op: None })
            && matches!(assign.lhs(), eir::Expr::UnderscoreExpr(_))
            && is_value(assign.rhs())
        {
            return Some("_".into());
        }
        if assign.op_kind() != (BinaryOp::Assignment { op: None }) {
            return None;
        }
        let (eir::Expr::PathExpr(lhs), eir::Expr::PathExpr(rhs)) = (assign.lhs(), assign.rhs()) else {
            return None;
        };
        if self.eir_sem.resolve_path_binding(rhs.path())? != value_binding {
            return None;
        }
        let target = self.eir_sem.resolve_path_binding(lhs.path())?;
        // no coercion of the value
        let rhs_ty = self.eir_sem.type_of_expr_opt(assign.rhs())?;
        if rhs_ty.adjusted.is_some_and(|adjusted| adjusted != rhs_ty.original) {
            return None;
        }
        let target_cs = self.rust_type_to_cs(&self.eir_sem.binding_ty(target));
        let value_cs = self.rust_type_to_cs(&self.eir_sem.binding_ty(value_binding));
        if target_cs != value_cs {
            return None;
        }
        let name = self.locals.borrow().get(&target).cloned()?;
        // the binding of the value is not declared, but its name is used nowhere else
        self.add_local(value_binding, name.clone());
        Some(name)
    }

    /// A unit variant of an identifier enum of serde_derive (see `serde_identifier`): `3u` for
    /// `__field3`, or `FlatIdentifier::Field(3)` of a flat one, as a pattern or a value.
    fn identifier_constant(&self, def: &ConstructableDef, pattern: bool) -> Option<String> {
        use crate::codegen::serde_identifier;
        let db = self.db;
        let ConstructableDef::EnumVariant(variant) = *def else { return None };
        let index = serde_identifier::identifier_variant_index(variant, db)?;
        let e = variant.parent_enum(db);
        if !serde_identifier::serde_identifier(e, db)?.flat {
            return Some(format!("{index}u"));
        }
        let field = self.flat_identifier_variant("Field")?;
        let other = serde_identifier::flat_other_type(e, db)?;
        let name = self.constructable_name_cs(&Constructable::new(field.into(), vec![other]));
        Some(if pattern { format!("{name}{{f_0: {index}u}}") } else { format!("{name}.ctor({index}u)") })
    }

    /// The C# value of a variant of an enum, or of a tuple struct, of `r2cs_cs_type` (`r2cs_cs` of
    /// the variant or the struct), where `{0}` is the field.
    fn cs_type_variant_value(&self, def: &ConstructableDef) -> Option<String> {
        self.cs_type_variant_attr(def, "r2cs_cs")
    }

    /// The C# type pattern (or constant) of a variant of an enum of `r2cs_cs_type`
    /// (`r2cs_cs_type` of the variant): the field of the variant is the value itself.
    fn cs_type_variant_pattern(&self, def: &ConstructableDef, pat: &eir::Pat) -> Option<String> {
        if crate::codegen::exceptions::is_exception_enum(def.adt(self.db), self.db) {
            let id = "r2cs_unsupported_exception_enum";
            crate::codegen::diagnostics::error(
                id,
                "a pattern of a variant of an enum of `r2cs_exception`",
                self.eir_sem.location(pat),
            );
            return Some(id.to_string());
        }
        self.cs_type_variant_attr(def, "r2cs_cs_type")
    }

    fn cs_type_variant_attr(&self, def: &ConstructableDef, attr: &str) -> Option<String> {
        let db = self.db;
        let variant = match *def {
            ConstructableDef::EnumVariant(variant) => variant,
            ConstructableDef::Struct(s) if attr == "r2cs_cs" => {
                crate::codegen::item_exclusion::r2cs_cs_type(hir::Adt::from(s), db)?;
                return crate::codegen::item_exclusion::attr_value(hir::Adt::from(s), attr, db);
            }
            _ => return None,
        };
        if crate::codegen::exceptions::is_exception_enum(def.adt(db), db) {
            return Some(self.cg.exception_variant_value(def).unwrap());
        }
        if crate::codegen::item_exclusion::is_cs_enum(def.adt(db), db) {
            return Some(self.cg.enum_variant_cs2(variant, vec![]));
        }
        crate::codegen::item_exclusion::r2cs_cs_type(def.adt(db), db)?;
        Some(crate::codegen::item_exclusion::attr_value(variant, attr, db).unwrap_or_else(|| {
            crate::codegen::diagnostics::error(
                "r2cs_unsupported_cs_type",
                format!("a variant without `{attr}` of an enum of `r2cs_cs_type`"),
                variant.name(db).as_str(),
            );
            "r2cs_unsupported_cs_type".to_string()
        }))
    }

    /// `FlatIdentifier::Other` for `__other` of a flat identifier enum of serde_derive (see
    /// `serde_identifier`), with its type arguments.
    fn flat_identifier_other(&self, def: &ConstructableDef) -> Option<(ConstructableDef, Vec<hir::Type<'db>>)> {
        use crate::codegen::serde_identifier;
        let ConstructableDef::EnumVariant(variant) = *def else { return None };
        if !serde_identifier::is_flat_other_variant(variant, self.db) {
            return None;
        }
        let other = serde_identifier::flat_other_type(variant.parent_enum(self.db), self.db)?;
        Some((self.flat_identifier_variant("Other")?.into(), vec![other]))
    }

    fn emit_pattern_ast(&self, pat: &eir::Pat) -> Code {
        match pat {
            eir::Pat::WildcardPat(_w) => "var _".into(),
            eir::Pat::IdentPat(ident_pat)
                if let Some(const_ref) = self.eir_sem.resolve_bind_pat_to_const(ident_pat) =>
            {
                match const_ref {
                    const_ref
                        if let Some(constructable) =
                            ConstructableDef::from_module_def(const_ref) =>
                    {
                        if let Some(constant) = self.identifier_constant(&constructable, true) {
                            return constant.into();
                        }
                        let ty_args = (self.eir_sem.type_of_pat(pat).unwrap().original)
                            .expect_adt_of(constructable.adt(self.db));

                        self.cg.constructable_pattern_cs(
                            &Constructable::new(constructable, ty_args),
                            vec![],
                            false,
                        )
                    }
                    _ => self.unsupported(
                        "r2cs_unsupported_pattern",
                        format!("an ident pattern resolved to {const_ref:?}"),
                        self.eir_sem.location(pat),
                    ),
                }
            }
            eir::Pat::IdentPat(ident_pat) => {
                let binding = self.eir_sem.binding_of(ident_pat).unwrap();
                let cs_local_name = self.alloc_binding(binding);
                if let Some(marker) = self.ref_mut_binding_violation(ident_pat) {
                    code!(marker, " ", cs_local_name)
                } else if let Some(sub) = ident_pat.pat() {
                    match sub {
                        // a value pattern binds with `and var` (`c @ b'1'..=b'9'`): C# has no
                        // designation after a relational or constant pattern
                        eir::Pat::RangePat(_) | eir::Pat::LiteralPat(_) | eir::Pat::OrPat(_) => {
                            code!("(", self.emit_pattern_ast(sub), ") and var ", cs_local_name)
                        }
                        _ => code!(self.emit_pattern_ast(sub), " ", cs_local_name),
                    }
                } else {
                    code!("var ", cs_local_name)
                }
            }
            eir::Pat::TupleStructPat(tuple_struct) => {
                let path = tuple_struct.path();
                if let Some(PathResolution::Def(module_def)) = self.eir_sem.resolve_pattern_path(path)
                    && let Some(def) = ConstructableDef::from_module_def(module_def)
                    && let Some(test) = self.cs_type_variant_pattern(&def, pat)
                {
                    // the field is the value itself
                    let fields = tuple_struct.fields().collect::<Vec<_>>();
                    return match fields.as_slice() {
                        [eir::Pat::WildcardPat(_)] => code!("(", test, ")"),
                        [field] => code!("((", test, ") and ", self.emit_pattern_ast(*field), ")"),
                        _ => unreachable!(),
                    };
                }

                let (constructable, field_count) = match self.eir_sem.resolve_pattern_path(path) {
                    Some(PathResolution::Def(module_def))
                        if let Some(def) = ConstructableDef::from_module_def(module_def) =>
                    {
                        let field_count = def.fields(self.db).len();
                        let (def, ty_args) = match self.flat_identifier_other(&def) {
                            Some(other) => other,
                            None => {
                                let ty_args = (self.eir_sem.type_of_pat(pat).unwrap().original)
                                    .expect_adt_of(def.adt(self.db));
                                (def, ty_args)
                            }
                        };
                        (Constructable::new(def, ty_args), field_count)
                    }
                    resolved => {
                        return self.unsupported(
                            "r2cs_unsupported_pattern",
                            format!("a tuple struct pattern resolved to {resolved:?}"),
                            self.eir_sem.location(pat),
                        );
                    }
                };

                let pattern_codes = self.resolve_tuple_like_struct(
                    field_count,
                    &tuple_struct.fields().collect::<Vec<_>>(),
                );

                let pattern_codes = pattern_codes
                    .iter()
                    .enumerate()
                    .map(|(indeex, pat_code)| code!(format("f_{indeex}: "), pat_code))
                    .collect();
                self.cg.constructable_pattern_cs(&constructable, pattern_codes, true)
            }
            eir::Pat::PathPat(path) => {
                let path = path.path();
                match self.eir_sem.resolve_pattern_path(path) {
                    Some(PathResolution::Def(ModuleDef::Const(const_))) => {
                        let evaluated = const_.eval_value(self.db).unwrap_or_else(|e| {
                            panic!(
                                "failed to evaluate const at {}: {e:?}",
                                self.eir_sem.location(pat),
                            )
                        });

                        let pat = self.emit_const_pat(evaluated);

                        code!("/* const ", self.const_path_cs(const_), " */ ", pat)
                    }
                    Some(PathResolution::Def(module_def))
                        if let Some(def) = ConstructableDef::from_module_def(module_def) =>
                    {
                        if let Some(constant) = self.identifier_constant(&def, true) {
                            return constant.into();
                        }
                        if let Some(test) = self.cs_type_variant_pattern(&def, pat) {
                            return code!("(", test, ")");
                        }
                        let ty_args = (self.eir_sem.type_of_pat(pat).unwrap().original)
                            .expect_adt_of(def.adt(self.db));
                        self.cg.constructable_pattern_cs(
                            &Constructable::new(def, ty_args),
                            vec![],
                            false,
                        )
                    }
                    resolved => self.unsupported(
                        "r2cs_unsupported_pattern",
                        format!("a path pattern resolved to {resolved:?}"),
                        self.eir_sem.location(pat),
                    ),
                }
            }
            eir::Pat::RecordPat(record_pat) => {
                let path = record_pat.path();
                let (constructable, _field_count) = match self.eir_sem.resolve_pattern_path(path) {
                    Some(PathResolution::Def(module_def))
                        if let Some(def) = ConstructableDef::from_module_def(module_def) =>
                    {
                        if crate::codegen::exceptions::is_exception_enum(def.adt(self.db), self.db) {
                            return self.cs_type_variant_pattern(&def, pat).unwrap().into();
                        }
                        let ty_args = (self.eir_sem.type_of_pat(pat).unwrap().original)
                            .expect_adt_of(def.adt(self.db));
                        let field_count = def.fields(self.db).len();
                        (Constructable::new(def, ty_args), field_count)
                    }
                    resolved => {
                        return self.unsupported(
                            "r2cs_unsupported_pattern",
                            format!("a record pattern resolved to {resolved:?}"),
                            self.eir_sem.location(pat),
                        );
                    }
                };

                let fields = record_pat.record_pat_field_list();
                let fields = fields.fields().collect::<Vec<_>>();
                if matches!(fields.as_slice(), []) {
                    self.cg.constructable_pattern_cs(&constructable, vec![], true)
                } else {
                    let pattern_codes = fields.iter().map(|field| {
                        let field_name = field.field_name().syntax_text().to_string();
                        let field_name_cs = names::field_name(&field_name);
                        if let Some(field_pat) = Some(field.pat()) {
                            code!(
                                format("{field_name_cs}: "),
                                self.emit_pattern_ast(field_pat)
                            )
                        } else {
                            let id = self.unsupported(
                                "r2cs_unsupported_pattern",
                                "a field shorthand without a binding",
                                self.eir_sem.location(pat),
                            );
                            code!(format("{field_name_cs}: "), id)
                        }
                    });
                    self.cg.constructable_pattern_cs(&constructable, pattern_codes.collect(), true)
                }
            }
            eir::Pat::LiteralPat(literal_pat) => match literal_pat.literal().kind() {
                eir::LiteralKind::Char(c) => {
                    fcode!(
                        "Rune{{Value:{int} /*'{c}'*/}}",
                        int = c.value().unwrap() as u32,
                        c = c.value().unwrap(),
                    )
                }
                // a constant pattern takes the type of the value: no cast
                eir::LiteralKind::Byte(_) => self.emit_literal_ast(literal_pat.literal()),
                // compared as a C# string of the bytes, a char per byte: a `[u8]` is not a constant in
                // C#, and the list pattern of the bytes compiles to a test per byte
                eir::LiteralKind::ByteString(bytes) => {
                    let value = bytes.value().unwrap();
                    let byte_chars = value.iter().map(|&b| b as char).collect::<String>();
                    fcode!("{{ByteChars:\"{value}\"}}", value = escape_cs(&byte_chars))
                }
                _ => self.emit_expr_str_ast(&eir::Expr::Literal(literal_pat.literal().clone())),
            },
            eir::Pat::OrPat(or_pat) => {
                let parts = or_pat.pats().map(|p| self.emit_pattern_ast(p));
                code!("(", join(parts, " or "), ")")
            }
            eir::Pat::SlicePat(slice_pat) => {
                let components = slice_pat.components();
                if let Some(slice) = components.slice() {
                    if !matches!(slice, eir::Pat::RestPat(_)) {
                        return self.unsupported(
                            "r2cs_unsupported_pattern",
                            "a binding of the rest of a slice pattern",
                            self.eir_sem.location(pat),
                        );
                    }
                    // a C# list pattern: `[a, .., b]`
                    let parts = (components.prefix().map(|p| self.emit_pattern_ast(p)))
                        .chain(std::iter::once(code!("..")))
                        .chain(components.suffix().map(|p| self.emit_pattern_ast(p)))
                        .collect::<Vec<_>>();
                    code!("[", join(parts, ", "), "]")
                } else {
                    code!(
                        "[",
                        join(components.prefix().map(|p| self.emit_pattern_ast(p)), ","),
                        "]"
                    )
                }
            }
            eir::Pat::TuplePat(tuple_pat) => {
                let type_ = self.eir_sem.type_of_pat(pat).unwrap();
                let field_count = type_.original.tuple_fields(self.db).len();
                let pattern_codes = self.resolve_tuple_like_struct(
                    field_count,
                    &tuple_pat.fields().collect::<Vec<_>>(),
                );

                code!("(", join(pattern_codes, ","), ")")
            }
            eir::Pat::RangePat(range_pat) => {
                // a `Rune` is not a constant in C#: compare its `Value` (`{Value: >=97 and <=122}`)
                let char_value = |p: &eir::Pat| match p {
                    eir::Pat::LiteralPat(literal_pat) => match literal_pat.literal().kind() {
                        eir::LiteralKind::Char(c) => c.value().ok().map(|c| c as u32),
                        _ => None,
                    },
                    _ => None,
                };
                let is_char = (range_pat.start().into_iter().chain(range_pat.end()))
                    .any(|p| char_value(p).is_some());
                let bound = |p: &eir::Pat| match char_value(p) {
                    Some(int) => fcode!("{int}"),
                    None => self.emit_pattern_ast(p),
                };
                let range = match (range_pat.start(), range_pat.op_kind(), range_pat.end()) {
                    (Some(lower), RangeOp::Exclusive, Some(upper)) => {
                        code!(
                            "(>=",
                            bound(lower),
                            " and <",
                            bound(upper),
                            ")"
                        )
                    }
                    (Some(lower), RangeOp::Inclusive, Some(upper)) => {
                        code!(
                            "(>=",
                            bound(lower),
                            " and <=",
                            bound(upper),
                            ")"
                        )
                    }
                    (Some(lower), RangeOp::Exclusive, None) => {
                        code!("(>=", bound(lower), ")")
                    }
                    (None, RangeOp::Exclusive, Some(upper)) => {
                        code!("(<", bound(upper), ")")
                    }
                    (None, RangeOp::Inclusive, Some(upper)) => {
                        code!("(<=", bound(upper), ")")
                    }
                    (lower, op, upper) => {
                        panic!(
                            "Bad pattern: {lower:?} {op:?} {upper:?}",
                            lower = lower.map(|_| "pattern"),
                            upper = upper.map(|_| "pattern")
                        )
                    }
                };
                if is_char { code!("{Value:", range, "}") } else { range }
            }
            eir::Pat::RefPat(ref_pat) => self.emit_pattern_ast(ref_pat.pat()),
            eir::Pat::RestPat(_) => panic!("Bad pattern: RestPat"),
        }
    }

    fn resolve_tuple_like_struct(&self, field_count: usize, patterns: &[&eir::Pat]) -> Vec<Code> {
        if matches!(patterns, [eir::Pat::RestPat(_)]) {
            vec![code!("_"); field_count]
        } else if let Some(position) = patterns
            .iter()
            .position(|p| matches!(p, eir::Pat::RestPat(_)))
        {
            let prefix = &patterns[..position];
            let suffix = &patterns[(position + 1)..];
            let mut pattern_codes = vec![code!("_"); field_count];
            for (pat, code) in prefix.iter().zip(pattern_codes.iter_mut()) {
                *code = self.emit_pattern_ast(pat);
            }
            for (pat, code) in suffix.iter().rev().zip(pattern_codes.iter_mut().rev()) {
                *code = self.emit_pattern_ast(pat);
            }

            pattern_codes
        } else {
            let pattern_codes = patterns.iter().map(|pat| self.emit_pattern_ast(pat));
            pattern_codes.collect::<Vec<_>>()
        }
    }

    fn emit_const_pat(&self, c: ConstValue<'db>) -> Code {
        match c.kind() {
            ConstValueKind::Bool(b) => code!(b.to_string()),
            ConstValueKind::Char(c) => fcode!("'{}'", escape_cs(&c.to_string())),
            ConstValueKind::Int(v) => fcode!("{v}"),
            ConstValueKind::Uint(v) => fcode!("{v}"),
            ConstValueKind::F32(v) => fcode!("{v}f"),
            ConstValueKind::F64(v) => fcode!("{v}"),
            ConstValueKind::Struct(v) => self.emit_const_constructable(v.into()),
            ConstValueKind::Enum(v) => self.emit_const_constructable(v.into()),
            ConstValueKind::Array(ary) => {
                code!(
                    "[",
                    join(ary.into_iter().map(|p| self.emit_const_pat(p)), ","),
                    "]"
                )
            }
            ConstValueKind::RawPtr(_) => panic!("Unexpected raw pointer constant"),
            ConstValueKind::Ref(value) => match value {
                ConstRefValue::Str(s) => fcode!("\"{}\"", escape_cs(&s)),
                ConstRefValue::Slice(ary) => {
                    code!(
                        "[",
                        join(ary.into_iter().map(|p| self.emit_const_pat(p)), ","),
                        "]"
                    )
                }
                ConstRefValue::Dyn(inner) => self.emit_const_pat(inner),
                ConstRefValue::Ref(inner) => self.emit_const_pat(inner),
            },
            ConstValueKind::FnPtr(_) => panic!("Unexpected function pointer constant"),
            ConstValueKind::Tuple(tuple) => {
                code!(
                    "(",
                    join(tuple.into_iter().map(|(_, p)| self.emit_const_pat(p)), ","),
                    ")"
                )
            }
            ConstValueKind::Error(msg) => panic!("Unexpected error constant: {msg}"),
        }
    }

    fn emit_const_constructable(&self, v: ConstVariantValue<'db, hir::Variant>) -> Code {
        let db = self.db;
        let constructable = Constructable::new(
            match v.def {
                hir::Variant::Struct(s) => s.into(),
                hir::Variant::Union(_) => panic!(),
                hir::Variant::EnumVariant(v) => v.into(),
            },
            generic_args_types(v.args, hir::GenericDef::from(v.def.adt(db))),
        );
        let fields = v
            .fields(db)
            .iter()
            .map(|&field| {
                    let field_value = v.get_field(field);
                    let field_name_cs = names::field_name(field.name(db).as_str());
                    code!(
                        format("{field_name_cs}: "),
                        self.emit_const_pat(field_value)
                    )
            })
            .collect();
        self.cg.constructable_pattern_cs(&constructable, fields, true)
    }

    /// Collect all binding IDs in a pattern.
    fn collect_bindings_in_pat_ast(&self, pat: &eir::Pat) -> Vec<Binding<'db>> {
        let mut result = Vec::new();
        self.collect_bindings_recursive_ast(pat, &mut result);
        result
    }

    fn collect_bindings_recursive_ast(&self, pat: &eir::Pat, result: &mut Vec<Binding<'db>>) {
        match pat {
            eir::Pat::IdentPat(ident_pat)
                if let Some(binding) = self.eir_sem.binding_of(ident_pat) =>
            {
                result.push(binding);
                if let Some(sub) = ident_pat.pat() {
                    self.collect_bindings_recursive_ast(sub, result);
                }
            }
            eir::Pat::IdentPat(_) => {}
            eir::Pat::LiteralPat(_) => {}
            eir::Pat::OrPat(pat) => pat
                .pats()
                .for_each(|pat| self.collect_bindings_recursive_ast(pat, result)),
            eir::Pat::PathPat(_) => {}
            eir::Pat::RangePat(pat) => {
                if let Some(start) = pat.start() {
                    self.collect_bindings_recursive_ast(start, result)
                }
                if let Some(end) = pat.end() {
                    self.collect_bindings_recursive_ast(end, result)
                }
            }
            eir::Pat::RecordPat(pat) => {
                pat.record_pat_field_list()
                    .fields()
                    .for_each(|field| self.collect_bindings_recursive_ast(field.pat(), result));
            }
            eir::Pat::RefPat(pat) => self.collect_bindings_recursive_ast(pat.pat(), result),
            eir::Pat::RestPat(_) => {}
            eir::Pat::SlicePat(pat) => {
                let components = pat.components();
                (components.prefix())
                    .for_each(|pat| self.collect_bindings_recursive_ast(pat, result));
                (components.suffix())
                    .for_each(|pat| self.collect_bindings_recursive_ast(pat, result));
            }
            eir::Pat::TuplePat(pat) => pat
                .fields()
                .for_each(|pat| self.collect_bindings_recursive_ast(pat, result)),
            eir::Pat::TupleStructPat(pat) => pat
                .fields()
                .for_each(|pat| self.collect_bindings_recursive_ast(pat, result)),
            eir::Pat::WildcardPat(_) => {}
        }
    }
}


