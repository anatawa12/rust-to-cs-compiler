//! Emission of the drop nodes made by `transformer::drop_scopes`.

use super::*;

impl<'g, 'db> EirEmitter<'g, 'db> {
    /// `d_x` for the binding `l_x`: the variable of its `using` or guard.
    fn drop_variable_of(&self, binding: Binding<'db>) -> String {
        let name = self.binding_name(binding);
        match name.strip_prefix("l_") {
            Some(rest) => format!("d_{rest}"),
            None => format!("d_{name}"),
        }
    }

    pub(super) fn emit_drop_track(&self, track: &eir::DropTrackExpr) -> Code {
        let value = self.emit_expr_str_ast(track.expr());
        match track.scope() {
            eir::DropDecl::Scope(index) => {
                code!(eir::DropDecl::scope_name(index), ".Track(", value, ")")
            }
            eir::DropDecl::Unsupported(id) => code!(id, "(", value, ")"),
            _ => unreachable!("the scope of DropTrackExpr"),
        }
    }

    pub(super) fn emit_drop_close(&self, close: &eir::DropCloseExpr) -> Code {
        let eir::DropDecl::Scope(index) = close.scope() else {
            unreachable!("the scope of DropCloseExpr");
        };
        let value = self.emit_expr_str_ast(close.expr());
        code!(eir::DropDecl::scope_name(index), ".CloseScope(", value, ")")
    }

    pub(super) fn emit_drop_move(&self, drop_move: &eir::DropMoveExpr) -> Code {
        let value = self.emit_expr_str_ast(drop_move.expr());
        let eir::Expr::PathExpr(path) = drop_move.expr() else {
            unreachable!("DropMoveExpr of a path");
        };
        let binding = (self.eir_sem.resolve_path_binding(path.path()))
            .expect("DropMoveExpr of a binding");
        code!(self.drop_variable_of(binding), ".Move(", value, ")")
    }

    pub(super) fn emit_drop_decl(&self, decl: &eir::DropDeclExpr) -> Code {
        let binding_of = |pat: &eir::IdentPat| {
            let binding = self.eir_sem.binding_of(pat).expect("binding of DropDecl");
            (self.drop_variable_of(binding), self.binding_name(binding))
        };
        match decl.decl() {
            eir::DropDecl::Using(pat) => {
                let (variable, name) = binding_of(&pat);
                code!("using var ", variable, " = ", name)
            }
            eir::DropDecl::Guard(pat) => {
                let (variable, name) = binding_of(&pat);
                code!("using var ", variable, " = DropGuard.Of(", name, ")")
            }
            eir::DropDecl::Scope(index) => {
                code!("using var ", eir::DropDecl::scope_name(index), " = new DropScope()")
            }
            eir::DropDecl::ScopeEnd(index) => {
                code!(eir::DropDecl::scope_name(index), ".Dispose()")
            }
            eir::DropDecl::Unsupported(id) => code!(id),
        }
    }
}
