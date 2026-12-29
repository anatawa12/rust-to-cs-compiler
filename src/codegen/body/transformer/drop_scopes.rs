use crate::new_eir_node;
use crate::codegen::body::eir::*;
use crate::codegen::body::{Binding, SyntheticInfo};
use crate::codegen::diagnostics;
use std::collections::HashMap;
use std::convert::Infallible;
use std::ops::ControlFlow;

def_transformer!(
    /// This transformer disposes the values that need it (see `CodeGenerator::needs_dispose`)
    /// where Rust drops them.
    ///
    /// - A binding (`let`, a pattern or a parameter) is disposed at the end of its scope by
    ///   `using var d_x = x;`, if it is never moved.
    /// - A binding moved on some paths only is held by `using var d_x = DropGuard.Of(x);`, and
    ///   `d_x.Move(x)` at the moves takes it out of the guard.
    /// - A binding moved on every path is not disposed here: the receiver disposes it.
    /// - A temporary that is only borrowed or discarded is disposed at the end of its statement:
    ///   `d_tmp.Track(temp)` with `using var d_tmp = new DropScope();` before the statement and
    ///   `d_tmp.Dispose();` after it. Where Rust drops it inside the statement, `CloseScope`
    ///   disposes it explicitly right after the value is made: `if` and `while` conditions
    ///   (`while` on each evaluation), block tails (also of closures and match arms) and returned
    ///   values. Those of `if let` live through the then branch, and `d_tmp.Dispose();` is at the
    ///   start of the else branch and after the `if`. Those of `match` live to its end.
    ///   `using var` disposes them when an exception leaves the statement.
    ///
    /// `drop(x)` is not a move but disposes early, as `Dispose` runs once.
    ///
    /// This runs before `TryToMatch`, to see `?` as an exit evaluated after its operand.
    pub struct DropScopes;
);

impl MutatingEirVisitor for DropScopes<'_, '_> {
    type Break = Infallible;

    fn visit_fn(&mut self, f: &mut Fn) -> ControlFlow<Self::Break> {
        let mut walker = Walker::new(self);
        walker.walk_fn(f);
        let dispositions = walker.dispositions();
        let mut walker = Walker::new(self);
        walker.dispositions = Some(dispositions);
        walker.walk_fn(f);
        ControlFlow::Continue(())
    }

    fn visit_expr(&mut self, _: &mut Expr) -> ControlFlow<Self::Break> {
        // constants and statics: nothing to dispose
        ControlFlow::Continue(())
    }
}

/// How the parent uses the value of an expression.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Use {
    /// moved (consumed)
    Move,
    /// borrowed as a place: a temporary lives to the end of the statement
    Borrow,
    /// dropped at once (`expr;` and `let _ = expr;`)
    Discard,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Disposition {
    /// never moved: `using`
    Using,
    /// moved on some paths: a guard
    Guard,
    /// moved on every path: nothing
    Moved,
}

/// Where a binding is declared: the item (statement or tail) of a block; `-1` for the bindings
/// declared before the items (parameters and patterns of arms and loops).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Position {
    block: usize,
    item: isize,
}

struct MoveSite {
    /// `None` in a closure or an async block, which runs later
    position: Option<Position>,
    /// not in a branch, a loop or the right of `&&` / `||` in the item
    unconditional: bool,
    /// the exits (`?`, `return`) the move is in, which run after it
    exit_ancestors: usize,
}

struct Frame {
    position: Position,
    cond_at_entry: usize,
    exits_at_entry: usize,
}

/// The scope of the temporaries of a statement, or `None` where a temporary is not supported.
struct TempScope {
    index: usize,
    used: bool,
    /// errors to write before the statement, to fail the C# build there
    errors: Vec<&'static str>,
    /// the scopes closed inside the statement (`CloseScope`), declared before it
    nested: Vec<usize>,
    /// the scopes ended after the statement (`if let`)
    ends: Vec<usize>,
}

/// The walk is done twice: the first (`dispositions` is `None`) finds the moves of the bindings
/// and decides how each is disposed, and the second rewrites the EIR.
struct Walker<'a, 'g, 'db> {
    t: &'a DropScopes<'g, 'db>,
    dispositions: Option<HashMap<Binding<'db>, Disposition>>,

    // the first walk
    declarations: HashMap<Binding<'db>, Position>,
    moves: HashMap<Binding<'db>, Vec<MoveSite>>,
    exits: HashMap<(usize, isize), usize>,
    frames: Vec<Frame>,
    cond: usize,
    exit_ancestors: usize,
    next_block: usize,

    // the second walk
    temp_scopes: Vec<Option<TempScope>>,
    next_scope: usize,
}

/// A binding declared by a pattern, to dispose.
struct Declared<'db> {
    pat: IdentPat,
    binding: Binding<'db>,
}

impl<'a, 'g, 'db> Walker<'a, 'g, 'db> {
    fn new(t: &'a DropScopes<'g, 'db>) -> Self {
        Self {
            t,
            dispositions: None,
            declarations: HashMap::new(),
            moves: HashMap::new(),
            exits: HashMap::new(),
            frames: Vec::new(),
            cond: 0,
            exit_ancestors: 0,
            next_block: 0,
            temp_scopes: Vec::new(),
            next_scope: 0,
        }
    }

    fn rewriting(&self) -> bool {
        self.dispositions.is_some()
    }

    fn dispositions(&self) -> HashMap<Binding<'db>, Disposition> {
        (self.declarations.iter())
            .map(|(&binding, &declared)| {
                let moves = self.moves.get(&binding).map(Vec::as_slice).unwrap_or_default();
                let exits = |item: isize| self.exits.get(&(declared.block, item)).copied();
                let always_moved = moves.iter().any(|site| {
                    site.unconditional
                        && site.position.is_some_and(|p| {
                            p.block == declared.block
                                && p.item > declared.item
                                && (declared.item + 1..p.item).all(|item| exits(item).is_none())
                                && exits(p.item).unwrap_or(0) == site.exit_ancestors
                        })
                });
                let disposition = if moves.is_empty() {
                    Disposition::Using
                } else if always_moved {
                    Disposition::Moved
                } else {
                    Disposition::Guard
                };
                (binding, disposition)
            })
            .collect()
    }

    fn disposition(&self, binding: Binding<'db>) -> Option<Disposition> {
        match &self.dispositions {
            Some(dispositions) => dispositions.get(&binding).copied(),
            None => self.declarations.contains_key(&binding).then_some(Disposition::Using),
        }
    }

    fn report(&mut self, id: &'static str, message: &str, location: String) {
        if !self.rewriting() {
            return;
        }
        diagnostics::error(id, message, location);
        if let Some(Some(scope)) = (self.temp_scopes.iter_mut()).rev().find(|s| s.is_some()) {
            scope.errors.push(id);
        }
    }
}

// blocks and statements
impl<'db> Walker<'_, '_, 'db> {
    fn walk_fn(&mut self, f: &mut Fn) {
        let mut params = Vec::new();
        for param in f.as_mut().param_list.as_mut().params.as_mut().iter_mut() {
            params.extend(self.declared_in(param.pat()));
        }
        if let Some(body) = &mut f.as_mut().body {
            self.walk_block(body, params, Use::Move);
        }
    }

    /// Walks the block whose bindings `declared` are declared before its items.
    fn walk_block(&mut self, block: &mut BlockExpr, declared: Vec<Declared<'db>>, use_: Use) {
        let id = self.next_block;
        self.next_block += 1;
        self.frames.push(Frame {
            position: Position { block: id, item: -1 },
            cond_at_entry: self.cond,
            exits_at_entry: self.exit_ancestors,
        });
        self.declare(&declared, Position { block: id, item: -1 });

        let block = block.as_mut();
        let mut statements = self.declarations_of(declared);
        let mut count = 0;
        for (index, mut stmt) in super::take_eir(&mut block.statements).into_iter().enumerate() {
            count += 1;
            let position = Position {
                block: id,
                item: index as isize,
            };
            self.frames.last_mut().unwrap().position = position;
            if self.is_early_let(&stmt) {
                // its temporaries are those of the statement around the block
                let declared = self.walk_stmt(&mut stmt);
                self.declare(&declared, position);
                statements.push(stmt);
                statements.extend(self.declarations_of(declared));
                continue;
            }
            self.push_temp_scope();
            let declared = self.walk_stmt(&mut stmt);
            self.declare(&declared, position);
            let scope = self.temp_scopes.pop().unwrap();
            let diverges = is_diverging_stmt(&stmt);
            statements.extend(self.errors_and_scope_start(&scope));
            statements.push(stmt);
            if let Some(scope) = &scope
                && !diverges
            {
                let ends = (scope.used.then_some(scope.index).into_iter())
                    .chain(scope.ends.iter().copied())
                    .collect::<Vec<_>>();
                for index in ends {
                    statements.push(self.decl_stmt(DropDecl::ScopeEnd(index)));
                }
            }
            statements.extend(self.declarations_of(declared));
        }
        if let Some(tail) = &mut block.tail_expr {
            self.frames.last_mut().unwrap().position = Position {
                block: id,
                item: count,
            };
            self.push_temp_scope();
            self.walk_expr(tail, use_);
            let scope = self.temp_scopes.pop().unwrap();
            statements.extend(self.errors_and_scope_start(&scope));
            // disposed after the value is made, before the bindings of the block (Rust 2024). A
            // tail in the statement form is left to `using` at the end of the block.
            if let Some(scope) = &scope
                && scope.used
                && !is_statement_like(tail)
            {
                self.close(tail, scope.index);
            }
        }
        block.statements = statements.into();
        self.frames.pop();
    }

    /// See `SyntheticBuilder::early_let_stmt`.
    fn is_early_let(&self, stmt: &Stmt) -> bool {
        let Stmt::LetStmt(let_stmt) = stmt else { return false };
        match let_stmt.node_info() {
            NodeInfo::Synthetic(id) => self.t.eir_sem.synthetic(id).early_let,
            _ => false,
        }
    }

    fn walk_stmt(&mut self, stmt: &mut Stmt) -> Vec<Declared<'db>> {
        let early = self.is_early_let(stmt);
        match stmt {
            Stmt::LetStmt(let_stmt) => {
                let let_stmt = let_stmt.as_mut();
                let binds = !matches!(let_stmt.pat, Pat::WildcardPat(_));
                let mut pinned = false;
                if let Some(initializer) = &mut let_stmt.initializer {
                    // `let x = &temp();` extends the temporary to the end of the block
                    if binds
                        && let Expr::RefExpr(ref_expr) = &*initializer
                        && self.is_temporary(ref_expr.expr())
                    {
                        let location = self.t.eir_sem.location(ref_expr.expr());
                        self.report(
                            "r2cs_unsupported_drop_extended_temporary",
                            "a temporary to dispose cannot live to the end of the block",
                            location,
                        );
                    }
                    // `let x = pin!(value);` also extends the temporary. `x` is a `Pin<&mut T>`,
                    // which is the value itself in C#: x is disposed as the value would be
                    pinned = binds
                        && matches!(&*initializer, Expr::PinExpr(_))
                        && self.is_temporary(initializer);
                    let use_ = if binds { Use::Move } else { Use::Discard };
                    match initializer {
                        // the pinned value moves into the binding (see `pinned`), not into a
                        // temporary of the statement
                        Expr::PinExpr(pin) if pinned => self.walk_expr(&mut pin.as_mut().expr, Use::Move),
                        _ => self.walk_expr(initializer, use_),
                    }
                }
                if let Some(let_else) = &mut let_stmt.let_else {
                    self.cond += 1;
                    self.walk_block(&mut let_else.as_mut().block_expr, vec![], Use::Move);
                    self.cond -= 1;
                }
                // a borrowed value is a temporary, which the scope disposes
                if early && let_stmt.initializer.as_ref().is_some_and(|init| self.is_autoref(init)) {
                    return vec![];
                }
                let mut declared = self.declared_in(&let_stmt.pat);
                if pinned
                    && declared.is_empty()
                    && let Pat::IdentPat(ident) = &let_stmt.pat
                    && let Some(binding) = self.t.eir_sem.binding_of(ident)
                {
                    declared.push(Declared { pat: ident.clone(), binding });
                } else if pinned {
                    let location = self.t.eir_sem.location(&let_stmt.pat);
                    self.report(
                        "r2cs_unsupported_drop_pinned_binding",
                        "a value to dispose can be pinned with `pin!` into a plain binding only",
                        location,
                    );
                }
                if let_stmt.initializer.is_none() && !declared.is_empty() {
                    let location = self.t.eir_sem.location(&let_stmt.pat);
                    self.report(
                        "r2cs_unsupported_drop_on_assign",
                        "a binding to dispose must be initialized where it is declared",
                        location,
                    );
                }
                declared
            }
            Stmt::ExprStmt(expr_stmt) => {
                self.walk_expr(&mut expr_stmt.as_mut().expr, Use::Discard);
                vec![]
            }
            Stmt::Item(_) | Stmt::Static(_) => vec![],
        }
    }

    fn declare(&mut self, declared: &[Declared<'db>], position: Position) {
        if !self.rewriting() {
            for declared in declared {
                self.declarations.insert(declared.binding, position);
            }
        }
    }

    fn push_temp_scope(&mut self) {
        self.temp_scopes.push(Some(TempScope {
            index: 0,
            used: false,
            errors: vec![],
            nested: vec![],
            ends: vec![],
        }));
    }

    /// The statements before the statement of the scope.
    fn errors_and_scope_start(&mut self, scope: &Option<TempScope>) -> Vec<Stmt> {
        let mut statements = Vec::new();
        if let Some(scope) = scope {
            for error in &scope.errors {
                statements.push(self.raw_stmt(code!(*error)));
            }
            let starts = (scope.nested.iter().copied())
                .chain(scope.used.then_some(scope.index))
                .collect::<Vec<_>>();
            for index in starts {
                statements.push(self.decl_stmt(DropDecl::Scope(index)));
            }
        }
        statements
    }

    /// The statements that dispose the bindings, after their declaration.
    fn declarations_of(&mut self, declared: Vec<Declared<'db>>) -> Vec<Stmt> {
        if !self.rewriting() {
            return vec![];
        }
        let mut statements = Vec::new();
        for declared in declared {
            match self.disposition(declared.binding) {
                Some(Disposition::Using) => {
                    statements.push(self.decl_stmt(DropDecl::Using(declared.pat)))
                }
                Some(Disposition::Guard) => {
                    statements.push(self.decl_stmt(DropDecl::Guard(declared.pat)))
                }
                Some(Disposition::Moved) | None => {}
            }
        }
        statements
    }

    fn decl_stmt(&self, decl: DropDecl) -> Stmt {
        let b = SyntheticBuilder::new(&self.t.eir_sem, None);
        b.expr_stmt(Expr::from(new_eir_node!(DropDeclExpr {
            decl,
            node_info: NodeInfo::None,
        })))
    }

    fn raw_stmt(&self, code: crate::codegen::output::Code) -> Stmt {
        let b = SyntheticBuilder::new(&self.t.eir_sem, None);
        b.expr_stmt(Expr::from(new_eir_node!(RawCodeExpr {
            code,
            divergent: false,
            node_info: NodeInfo::None,
        })))
    }

    /// The by-value bindings of the pattern to dispose. A binding of a tuple or an enum holding
    /// one is reported.
    fn declared_in(&mut self, pat: &Pat) -> Vec<Declared<'db>> {
        let mut idents = Vec::new();
        collect_ident_pats(pat, &mut idents);
        let mut declared: Vec<Declared<'db>> = Vec::new();
        for ident in idents {
            let sem = &self.t.eir_sem;
            let Some(binding) = sem.binding_of(&ident) else {
                continue;
            };
            if sem.resolve_bind_pat_to_const(&ident).is_some()
                || declared.iter().any(|d| d.binding == binding)
            {
                continue;
            }
            if let Some(mode) = sem.binding_mode_of(&ident)
                && mode != hir::BindingMode::Move
            {
                continue;
            }
            let ty = sem.binding_ty(binding);
            if self.t.needs_dispose(&ty) {
                declared.push(Declared {
                    pat: ident,
                    binding,
                });
            } else if self.t.holds_disposable(&ty) {
                let location = sem.location(&ident);
                self.report(
                    "r2cs_unsupported_drop_in_holder",
                    "a tuple or an enum holding a value to dispose must be destructured",
                    location,
                );
            }
        }
        declared
    }
}

fn collect_ident_pats(pat: &Pat, result: &mut Vec<IdentPat>) {
    match pat {
        Pat::IdentPat(ident) => {
            result.push(ident.clone());
            if let Some(pat) = ident.pat() {
                collect_ident_pats(pat, result);
            }
        }
        Pat::OrPat(or) => or.pats().for_each(|p| collect_ident_pats(p, result)),
        Pat::RecordPat(record) => (record.record_pat_field_list().fields())
            .for_each(|field| collect_ident_pats(field.pat(), result)),
        Pat::RefPat(_) => {
            // bound by reference
        }
        Pat::SlicePat(slice) => {
            let components = slice.components();
            (components.prefix().chain(components.slice()).chain(components.suffix()))
                .for_each(|p| collect_ident_pats(p, result))
        }
        Pat::TuplePat(tuple) => tuple.fields().for_each(|p| collect_ident_pats(p, result)),
        Pat::TupleStructPat(tuple) => tuple.fields().for_each(|p| collect_ident_pats(p, result)),
        Pat::LiteralPat(_)
        | Pat::PathPat(_)
        | Pat::RangePat(_)
        | Pat::RestPat(_)
        | Pat::WildcardPat(_) => {}
    }
}

/// An expression emitted as statements, which `CloseScope` cannot wrap.
fn is_statement_like(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::BlockExpr(_)
            | Expr::IfExpr(_)
            | Expr::TryCatchExpr(_)
            | Expr::MatchExpr(_)
            | Expr::LoopExpr(_)
            | Expr::WhileExpr(_)
            | Expr::ForExpr(_)
            | Expr::MacroStmts(_)
            | Expr::ReturnExpr(_)
            | Expr::BreakExpr(_)
            | Expr::ContinueExpr(_)
            | Expr::PanicExpr(_)
            | Expr::RawCodeExpr(_)
    )
}

fn is_diverging_stmt(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::ExprStmt(e) if matches!(
            e.expr(),
            Expr::ReturnExpr(_) | Expr::BreakExpr(_) | Expr::ContinueExpr(_) | Expr::PanicExpr(_)
        )
    )
}

// expressions
impl<'db> Walker<'_, '_, 'db> {
    /// Whether the type of the expression is borrowed by an adjustment (autoref).
    fn is_autoref(&self, expr: &Expr) -> bool {
        self.t.eir_sem.type_of_expr_opt(expr).is_some_and(|info| {
            !info.original.is_reference() && info.adjusted.is_some_and(|ty| ty.is_reference())
        })
    }

    /// A value made by the expression (not a place) that needs dispose.
    fn is_temporary(&self, expr: &Expr) -> bool {
        let value = match expr {
            Expr::PathExpr(_)
            | Expr::FieldExpr(_)
            | Expr::IndexExpr(_)
            | Expr::BlockExpr(_)
            | Expr::IfExpr(_)
            | Expr::TryCatchExpr(_)
            | Expr::MatchExpr(_)
            | Expr::LoopExpr(_)
            | Expr::WhileExpr(_)
            | Expr::ForExpr(_)
            | Expr::MacroStmts(_)
            | Expr::RawCodeExpr(_)
            | Expr::ReturnExpr(_)
            | Expr::BreakExpr(_)
            | Expr::ContinueExpr(_)
            | Expr::PanicExpr(_)
            | Expr::DropTrackExpr(_)
            | Expr::DropCloseExpr(_)
            | Expr::DropMoveExpr(_)
            | Expr::DropDeclExpr(_) => false,
            Expr::PrefixExpr(prefix) => prefix.op_kind() != UnaryOp::Deref,
            _ => true,
        };
        // the temporary of `pin!(x)` is x, not the `Pin<&mut T>`
        let value_expr = match expr {
            Expr::PinExpr(pin) => pin.expr(),
            _ => expr,
        };
        value
            && (self.t.eir_sem.type_of_expr_opt(value_expr))
                .is_some_and(|info| self.t.needs_dispose(&info.original))
    }

    fn binding_of_path(&self, expr: &Expr) -> Option<Binding<'db>> {
        let Expr::PathExpr(path) = expr else {
            return None;
        };
        let binding = self.t.eir_sem.resolve_path_binding(path.path())?;
        self.disposition(binding).map(|_| binding)
    }

    fn is_mem_drop(&self, callee: &Expr) -> bool {
        let Expr::PathExpr(path) = callee else {
            return false;
        };
        let drop = self.t.lang_items.mem_drop();
        drop.is_some()
            && matches!(
                self.t.eir_sem.resolve_path(path.path()),
                Some(hir::PathResolution::Def(hir::ModuleDef::Function(f))) if Some(f) == drop
            )
    }

    fn walk_expr(&mut self, expr: &mut Expr, use_: Use) {
        let use_ = if self.is_autoref(expr) { Use::Borrow } else { use_ };

        if let Some(binding) = self.binding_of_path(expr) {
            if use_ == Use::Move {
                self.moved(binding, expr);
            }
            return;
        }
        // `pin!` gives a `Pin<&mut T>`: moving it does not move the temporary
        let temporary =
            (use_ != Use::Move || matches!(expr, Expr::PinExpr(_))) && self.is_temporary(expr);

        // a call that throws leaves as `?` does
        if self.t.is_throwing_form(expr) {
            self.exit();
            self.exit_ancestors += 1;
            self.walk_children(expr, use_);
            self.exit_ancestors -= 1;
        } else {
            self.walk_children(expr, use_);
        }

        if temporary && self.rewriting() {
            self.track(expr);
        }
    }

    fn moved(&mut self, binding: Binding<'db>, expr: &mut Expr) {
        if !self.rewriting() {
            let site = MoveSite {
                position: self.frames.last().map(|f| f.position),
                unconditional: (self.frames.last()).is_some_and(|f| f.cond_at_entry == self.cond),
                exit_ancestors: self.exit_ancestors
                    - self.frames.last().map_or(0, |f| f.exits_at_entry),
            };
            self.moves.entry(binding).or_default().push(site);
        } else if self.disposition(binding) == Some(Disposition::Guard) {
            let node_info = NodeInfo::Synthetic(self.same_info(expr));
            let inner = super::take_eir(expr);
            *expr = Expr::from(new_eir_node!(DropMoveExpr {
                expr: inner,
                node_info,
            }));
        }
    }

    /// `d_tmp.Track(expr)` in the innermost statement.
    fn track(&mut self, expr: &mut Expr) {
        let decl = match self.temp_scopes.last_mut() {
            Some(Some(scope)) => {
                if !scope.used {
                    scope.used = true;
                    scope.index = self.next_scope;
                    self.next_scope += 1;
                }
                DropDecl::Scope(scope.index)
            }
            _ => {
                let id = "r2cs_unsupported_drop_temporary";
                diagnostics::error(
                    id,
                    "a temporary to dispose must be in a statement or a block tail",
                    self.t.eir_sem.location(&*expr),
                );
                DropDecl::Unsupported(id)
            }
        };
        let node_info = NodeInfo::Synthetic(self.same_info(expr));
        let inner = super::take_eir(expr);
        *expr = Expr::from(new_eir_node!(DropTrackExpr {
            scope: decl,
            expr: inner,
            node_info,
        }));
    }

    /// A synthetic info with the type information of the expression, for a node wrapping it.
    fn same_info(&self, expr: &Expr) -> SyntheticId {
        let sem = &self.t.eir_sem;
        let info = sem.type_of_expr_opt(expr);
        let origin = match expr.node_info() {
            NodeInfo::Ast(ast) => Some(syntax::AstNode::syntax(&ast).clone()),
            NodeInfo::Synthetic(id) => sem.synthetic(id).origin,
            NodeInfo::None => None,
        };
        sem.new_synthetic(SyntheticInfo {
            origin,
            ty: info.as_ref().map(|info| info.original.clone()),
            adjusted: info.and_then(|info| info.adjusted),
            ..Default::default()
        })
    }

    fn exit(&mut self) {
        if !self.rewriting() {
            for frame in &self.frames {
                let key = (frame.position.block, frame.position.item);
                *self.exits.entry(key).or_default() += 1;
            }
        }
    }

    /// Walks the closure or async block body, which runs later, apart from the frames.
    fn walk_deferred(&mut self, f: impl FnOnce(&mut Self)) {
        let frames = std::mem::take(&mut self.frames);
        let exit_ancestors = std::mem::take(&mut self.exit_ancestors);
        self.cond += 1;
        f(self);
        self.cond -= 1;
        self.exit_ancestors = exit_ancestors;
        self.frames = frames;
    }

    fn conditional(&mut self, f: impl FnOnce(&mut Self)) {
        self.cond += 1;
        f(self);
        self.cond -= 1;
    }

    /// Walks an expression where a temporary is not supported (without a statement).
    fn without_temp_scope(&mut self, f: impl FnOnce(&mut Self)) {
        self.temp_scopes.push(None);
        f(self);
        self.temp_scopes.pop();
    }

    /// The bindings of the `let`s in the condition (`if let` and let chains), declared in the
    /// branch.
    fn declared_in_condition(&mut self, condition: &Expr, result: &mut Vec<Declared<'db>>) {
        match condition {
            Expr::LetExpr(let_expr) => result.extend(self.declared_in(let_expr.pat())),
            Expr::BinExpr(bin) if matches!(bin.op_kind(), BinaryOp::LogicOp(LogicOp::And)) => {
                self.declared_in_condition(bin.lhs(), result);
                self.declared_in_condition(bin.rhs(), result);
            }
            _ => {}
        }
    }

    fn walk_children(&mut self, expr: &mut Expr, use_: Use) {
        match expr {
            Expr::CallExpr(call) => {
                let call = call.as_mut();
                let is_drop = self.is_mem_drop(&call.expr);
                self.walk_expr(&mut call.expr, Use::Borrow);
                for arg in call.arg_list.as_mut().args.as_mut().iter_mut() {
                    // `drop(x)` disposes early: not a move (see the type doc)
                    let use_ = if is_drop && self.binding_of_path(arg).is_some() {
                        Use::Borrow
                    } else {
                        Use::Move
                    };
                    self.walk_expr(arg, use_);
                }
            }
            Expr::AwaitExpr(e) => self.walk_expr(&mut e.as_mut().expr, Use::Move),
            Expr::CastExpr(e) => self.walk_expr(&mut e.as_mut().expr, Use::Move),
            Expr::TryExpr(e) => {
                self.exit();
                self.exit_ancestors += 1;
                self.walk_expr(&mut e.as_mut().expr, Use::Move);
                self.exit_ancestors -= 1;
            }
            Expr::ReturnExpr(e) => {
                self.exit();
                self.exit_ancestors += 1;
                if let Some(value) = &mut e.as_mut().expr {
                    // the temporaries are dropped after the value is made
                    if let Some(index) = self.closed_scope(value)
                    {
                        self.close(value, index);
                    }
                }
                self.exit_ancestors -= 1;
            }
            Expr::BreakExpr(e) => {
                self.exit();
                if let Some(value) = &mut e.as_mut().expr {
                    self.walk_expr(value, Use::Move);
                }
            }
            Expr::ContinueExpr(_) => self.exit(),
            Expr::PanicExpr(e) => {
                self.exit();
                self.walk_expr(&mut e.as_mut().message, Use::Borrow);
            }
            Expr::PrefixExpr(e) => {
                let use_ = if e.op_kind() == UnaryOp::Deref {
                    Use::Borrow
                } else {
                    Use::Move
                };
                self.walk_expr(&mut e.as_mut().expr, use_);
            }
            Expr::BinExpr(bin) => {
                let op = bin.op_kind();
                let bin = bin.as_mut();
                match op {
                    BinaryOp::Assignment { .. } => {
                        self.walk_expr(&mut bin.rhs, Use::Move);
                        let ty = self.t.eir_sem.type_of_expr_opt(&bin.lhs);
                        if ty.is_some_and(|info| self.t.needs_dispose(&info.original)) {
                            let location = self.t.eir_sem.location(&bin.lhs);
                            self.report(
                                "r2cs_unsupported_drop_on_assign",
                                "an assignment to a value to dispose drops the old value",
                                location,
                            );
                        }
                        self.walk_expr(&mut bin.lhs, Use::Borrow);
                    }
                    BinaryOp::CmpOp(_) => {
                        self.walk_expr(&mut bin.lhs, Use::Borrow);
                        self.walk_expr(&mut bin.rhs, Use::Borrow);
                    }
                    BinaryOp::LogicOp(_) => {
                        self.walk_expr(&mut bin.lhs, Use::Move);
                        self.conditional(|this| this.walk_expr(&mut bin.rhs, Use::Move));
                    }
                    BinaryOp::ArithOp(_) => {
                        self.walk_expr(&mut bin.lhs, Use::Move);
                        self.walk_expr(&mut bin.rhs, Use::Move);
                    }
                }
            }
            Expr::FieldExpr(e) => self.walk_expr(&mut e.as_mut().expr, Use::Borrow),
            Expr::IndexExpr(e) => {
                let e = e.as_mut();
                self.walk_expr(&mut e.base, Use::Borrow);
                self.walk_expr(&mut e.index, Use::Move);
            }
            Expr::RefExpr(e) => self.walk_expr(&mut e.as_mut().expr, Use::Borrow),
            // `pin!(x)` moves x into its temporary (see `is_temporary`)
            Expr::PinExpr(e) => self.walk_expr(&mut e.as_mut().expr, Use::Move),
            Expr::RecordExpr(record) => {
                let list = record.as_mut().record_expr_field_list.as_mut();
                for field in list.fields.as_mut().iter_mut() {
                    self.walk_expr(&mut field.as_mut().expr, Use::Move);
                }
                if let Some(spread) = &mut list.spread {
                    self.walk_expr(spread, Use::Move);
                }
            }
            Expr::TupleExpr(e) => {
                for field in e.as_mut().fields.as_mut().iter_mut() {
                    self.walk_expr(field, Use::Move);
                }
            }
            Expr::ArrayElementListExpr(e) => {
                for element in e.as_mut().elements.as_mut().iter_mut() {
                    self.walk_expr(element, Use::Move);
                }
            }
            Expr::VecListExpr(e) => {
                for element in e.as_mut().elements.as_mut().iter_mut() {
                    self.walk_expr(element, Use::Move);
                }
            }
            Expr::ArrayRepeatExpr(e) => {
                let e = e.as_mut();
                self.walk_expr(&mut e.initializer, Use::Move);
                self.walk_expr(&mut e.repeat, Use::Move);
            }
            Expr::VecRepeatExpr(e) => {
                let e = e.as_mut();
                self.walk_expr(&mut e.initializer, Use::Move);
                self.walk_expr(&mut e.repeat, Use::Move);
            }
            Expr::RangeExpr(range) => {
                let range = range.as_mut();
                if let Some(start) = &mut range.start {
                    self.walk_expr(start, Use::Move);
                }
                if let Some(end) = &mut range.end {
                    self.walk_expr(end, Use::Move);
                }
            }
            Expr::FormatArgsExpr(e) => {
                for segment in e.as_mut().segments.as_mut().iter_mut() {
                    if let FormatArgsSegment::Expr(expr) = segment {
                        self.walk_expr(expr, Use::Borrow);
                    }
                }
            }
            Expr::LetExpr(e) => self.walk_expr(&mut e.as_mut().expr, Use::Borrow),
            Expr::BlockExpr(block) => match block.modifier() {
                None | Some(BlockModifier::Unsafe) | Some(BlockModifier::Label(_)) => {
                    self.walk_block(block, vec![], use_)
                }
                _ => self.walk_deferred(|this| this.walk_block(block, vec![], Use::Move)),
            },
            Expr::MacroStmts(stmts) => {
                // the statements are in the enclosing C# block: walked as a block of its own
                let stmts = stmts.as_mut();
                let mut block = new_eir_node!(BlockExpr {
                    modifier: None,
                    statements: super::take_eir(&mut stmts.statements),
                    tail_expr: stmts.tail_expr.take(),
                    node_info: NodeInfo::None,
                });
                self.walk_block(&mut block, vec![], use_);
                let block = block.into_inner();
                stmts.statements = block.statements;
                stmts.tail_expr = block.tail_expr;
            }
            Expr::IfExpr(if_expr) => self.walk_if(if_expr, use_),
            Expr::TryCatchExpr(try_catch) => {
                let try_catch = try_catch.as_mut();
                self.walk_block(&mut try_catch.try_block, vec![], use_);
                let declared = self.declared_in(&try_catch.pat);
                self.conditional(|this| this.walk_block(&mut try_catch.handler, declared, use_));
            }
            Expr::ResultConvExpr(e) => self.walk_expr(&mut e.as_mut().expr, Use::Move),
            Expr::MatchExpr(match_expr) => {
                let match_expr = match_expr.as_mut();
                self.walk_expr(&mut match_expr.expr, Use::Borrow);
                self.conditional(|this| {
                    let arms = match_expr.match_arm_list.as_mut();
                    for arm in arms.arms.as_mut().iter_mut() {
                        let arm = arm.as_mut();
                        let declared = this.declared_in(&arm.pat);
                        if let Some(guard) = &mut arm.guard {
                            this.walk_expr(guard, Use::Move);
                        }
                        this.walk_as_block(&mut arm.expr, declared, use_);
                    }
                });
            }
            Expr::WhileExpr(while_expr) => {
                let while_expr = while_expr.as_mut();
                let mut declared = Vec::new();
                self.declared_in_condition(&while_expr.condition, &mut declared);
                let is_let = !declared.is_empty() || contains_let(&while_expr.condition);
                self.conditional(|this| {
                    let condition = &mut while_expr.condition;
                    if is_let {
                        // the temporaries live through the body
                        this.without_temp_scope(|this| this.walk_expr(condition, Use::Move));
                    } else if let Some(index) =
                        this.closed_scope(condition)
                    {
                        // dropped on each evaluation
                        this.close(condition, index);
                    }
                    this.walk_block(&mut while_expr.loop_body, declared, Use::Move);
                });
            }
            Expr::LoopExpr(loop_expr) => {
                let body = &mut loop_expr.as_mut().loop_body;
                self.conditional(|this| this.walk_block(body, vec![], Use::Move));
            }
            Expr::ForExpr(for_expr) => {
                let for_expr = for_expr.as_mut();
                self.walk_expr(&mut for_expr.iterable, Use::Move);
                let declared = self.declared_in(&for_expr.pat);
                self.conditional(|this| this.walk_block(&mut for_expr.loop_body, declared, Use::Move));
            }
            Expr::ClosureExpr(closure) => {
                let closure = closure.as_mut();
                let declared = (closure.param_list.params())
                    .flat_map(|param| self.declared_in(param.pat()))
                    .collect();
                let body = &mut closure.body;
                self.walk_deferred(|this| this.walk_as_block(body, declared, Use::Move));
            }
            Expr::PathExpr(_)
            | Expr::Literal(_)
            | Expr::UnderscoreExpr(_)
            | Expr::RawCodeExpr(_)
            | Expr::DropTrackExpr(_)
            | Expr::DropCloseExpr(_)
            | Expr::DropMoveExpr(_)
            | Expr::DropDeclExpr(_) => {}
        }
    }

    fn walk_if(&mut self, if_expr: &mut IfExpr, use_: Use) {
        let if_expr = if_expr.as_mut();
        let mut declared = Vec::new();
        self.declared_in_condition(&if_expr.condition, &mut declared);
        let is_let = contains_let(&if_expr.condition);
        let condition = &mut if_expr.condition;
        let scope = self.closed_scope(condition);
        // `if c`: dropped right after the condition. `if let`: the temporaries live through
        // the then branch, and are dropped before the else branch (Rust 2024).
        let else_scope = match scope {
            Some(index) if is_let => {
                self.end_after_statement(index);
                Some(index)
            }
            Some(index) => {
                self.close(condition, index);
                None
            }
            None => None,
        };
        self.conditional(|this| {
            this.walk_block(&mut if_expr.then_branch, declared, use_);
            match &mut if_expr.else_branch {
                Some(ElseBranch::Block(block)) => this.walk_block(block, vec![], use_),
                Some(ElseBranch::IfExpr(else_if)) => this.walk_if(else_if, use_),
                None => {}
            }
        });
        if let Some(index) = else_scope {
            let end = self.decl_stmt(DropDecl::ScopeEnd(index));
            if_expr.else_branch = match if_expr.else_branch.take() {
                Some(ElseBranch::Block(mut block)) => {
                    let inner = block.as_mut();
                    let mut statements = vec![end];
                    statements.extend(super::take_eir(&mut inner.statements).into_vec());
                    inner.statements = statements.into();
                    Some(ElseBranch::Block(block))
                }
                // `else if ..` → `else { d_tmp.Dispose(); if .. }`
                Some(ElseBranch::IfExpr(else_if)) => Some(ElseBranch::Block(new_eir_node!(BlockExpr {
                    modifier: None,
                    statements: vec![end].into(),
                    tail_expr: Some(Expr::from(else_if)),
                    node_info: NodeInfo::None,
                }))),
                None => None,
            };
        }
    }

    /// Walks the expression (a moved value) in a scope of its own, declared before the innermost
    /// statement, and returns the scope if a temporary is in it. Its temporaries are disposed by `close` or by
    /// [`Self::end_after_statement`].
    fn closed_scope(&mut self, expr: &mut Expr) -> Option<usize> {
        self.push_temp_scope();
        self.walk_expr(expr, Use::Move);
        let scope = self.temp_scopes.pop().unwrap().unwrap();
        match self.temp_scopes.last_mut() {
            Some(Some(enclosing)) => {
                enclosing.errors.extend(scope.errors);
                enclosing.nested.extend(scope.nested);
                enclosing.ends.extend(scope.ends);
                if scope.used {
                    enclosing.nested.push(scope.index);
                }
                scope.used.then_some(scope.index)
            }
            _ => {
                if scope.used && self.rewriting() {
                    diagnostics::error(
                        "r2cs_unsupported_drop_temporary",
                        "a temporary to dispose must be in a statement or a block tail",
                        self.t.eir_sem.location(&*expr),
                    );
                }
                None
            }
        }
    }

    /// `d_tmp.Dispose();` after the innermost statement.
    fn end_after_statement(&mut self, index: usize) {
        if let Some(Some(enclosing)) = self.temp_scopes.last_mut() {
            enclosing.ends.push(index);
        }
    }

    /// `d_tmp.CloseScope(expr)`.
    fn close(&mut self, expr: &mut Expr, index: usize) {
        // (a call returning `()` is not a value in C#: the `using` of the scope disposes them)
        if !self.rewriting()
            || (self.t.eir_sem.type_of_expr_opt(expr)).is_some_and(|info| info.original.is_unit())
        {
            return;
        }
        let node_info = NodeInfo::Synthetic(self.same_info(expr));
        let inner = super::take_eir(expr);
        *expr = Expr::from(new_eir_node!(DropCloseExpr {
            scope: DropDecl::Scope(index),
            expr: inner,
            node_info,
        }));
    }

    /// The expression of a match arm, whose pattern declares `declared`, or of a closure body.
    fn walk_as_block(&mut self, expr: &mut Expr, declared: Vec<Declared<'db>>, use_: Use) {
        if let Expr::BlockExpr(block) = expr
            && block.modifier().is_none()
        {
            self.walk_block(block, declared, use_);
            return;
        }
        // as the tail of a block, made a block if the bindings are disposed
        let mut block = new_eir_node!(BlockExpr {
            modifier: None,
            statements: vec![].into(),
            tail_expr: Some(super::take_eir(expr)),
            node_info: NodeInfo::None,
        });
        self.walk_block(&mut block, declared, use_);
        if block.statements().next().is_some() {
            *expr = Expr::from(block);
        } else {
            *expr = block.into_inner().tail_expr.unwrap();
        }
    }
}

/// Whether the condition has `let` (`if let`, `while let` and let chains).
fn contains_let(condition: &Expr) -> bool {
    match condition {
        Expr::LetExpr(_) => true,
        Expr::BinExpr(bin) if matches!(bin.op_kind(), BinaryOp::LogicOp(LogicOp::And)) => {
            contains_let(bin.lhs()) || contains_let(bin.rhs())
        }
        _ => false,
    }
}

