//! The cfg predicates on the operating system (`windows`, `unix`, `target_os`, `target_family`).
//!
//! The transpiler runs on one machine, and the C# output runs on every OS, so they cannot be
//! evaluated when transpiling. `cfg!(..)` becomes a check at run time (`Cfg.IsWindows()` etc.);
//! `#[cfg(..)]`, `#[cfg_attr(..)]` and `cfg_select!` on them are reported
//! (`r2cs_unsupported_os_cfg`): such code is written with `if cfg!(..)`, or hand-written in C#
//! (`r2cs_native`).

use crate::codegen::CodeGenerator;
use crate::codegen::diagnostics;
use cfg::{CfgAtom, CfgExpr, CfgOptions};
use syntax::ast::{self, HasAttrs};
use syntax::{AstNode, SyntaxKind, WalkEvent};

pub const ERROR_ID: &str = "r2cs_unsupported_os_cfg";

static REPORTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Reports a cfg on the OS (`what`). The C# output names the error once, at the end of the crate
/// (`take_reported`).
pub fn report(what: impl std::fmt::Display, location: impl std::fmt::Display) {
    REPORTED.store(true, std::sync::atomic::Ordering::Relaxed);
    diagnostics::error(
        ERROR_ID,
        format!("{what} on the OS: the C# output runs on every OS (use `if cfg!(..)`, or `r2cs_native`)"),
        location,
    );
}

/// Whether a cfg on the OS was reported since the last call.
pub fn take_reported() -> bool {
    REPORTED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

const OS_FLAGS: &[&str] = &["windows", "unix"];
const OS_KEYS: &[&str] = &["target_os", "target_family"];

fn is_os_atom(atom: &CfgAtom) -> bool {
    match atom {
        CfgAtom::Flag(flag) => OS_FLAGS.contains(&flag.as_str()),
        CfgAtom::KeyValue { key, .. } => OS_KEYS.contains(&key.as_str()),
    }
}

pub fn mentions_os(expr: &CfgExpr) -> bool {
    match expr {
        CfgExpr::Invalid => false,
        CfgExpr::Atom(atom) => is_os_atom(atom),
        CfgExpr::All(exprs) | CfgExpr::Any(exprs) => exprs.iter().any(mentions_os),
        CfgExpr::Not(expr) => mentions_os(expr),
    }
}

/// The OSes that the C# output runs on: `(unix, target_os)`. `target_family` is `unix` or
/// `windows`, as the flags.
const OSES: &[(bool, &str)] = &[(false, "windows"), (true, "linux"), (true, "macos")];

/// The value of the atom on the OS (`unix`, `target_os`), or `None` if it is not an atom on the OS.
fn os_atom_value(atom: &CfgAtom, (unix, os): (bool, &str)) -> Option<bool> {
    let family = if unix { "unix" } else { "windows" };
    match atom {
        CfgAtom::Flag(flag) => match flag.as_str() {
            "unix" => Some(unix),
            "windows" => Some(!unix),
            _ => None,
        },
        CfgAtom::KeyValue { key, value } => match key.as_str() {
            "target_os" => Some(value.as_str() == os),
            "target_family" => Some(value.as_str() == family),
            _ => None,
        },
    }
}

/// The value of the predicate on every OS that the C# output runs on (Windows, Linux and macOS):
/// the same on all of them (`any(unix, windows)` is true, and `all(windows, not(r2cs))` false when
/// transpiling), or `None` if it depends on the OS.
pub fn value_on_every_os(expr: &CfgExpr, options: &CfgOptions) -> Option<bool> {
    let mut value = None;
    for &os in OSES {
        let result = expr.fold(&|atom| os_atom_value(atom, os).unwrap_or_else(|| options.check_atom(atom)))?;
        match value {
            None => value = Some(result),
            Some(v) if v != result => return None,
            Some(_) => {}
        }
    }
    value
}

/// The predicate of `cfg!(..)`, from the token tree of the call.
pub fn parse_cfg_macro_arg(tt: &ast::TokenTree) -> CfgExpr {
    let text = tt.syntax().text().to_string();
    let inner = text
        .strip_prefix('(')
        .and_then(|x| x.strip_suffix(')'))
        .unwrap_or(&text);
    let file = syntax::SourceFile::parse(&format!("#[cfg({inner})] fn f() {{}}"), syntax::Edition::CURRENT).tree();
    (file.syntax().descendants().find_map(ast::CfgMeta::cast))
        .and_then(|meta| meta.cfg_predicate())
        .map(CfgExpr::parse_from_ast)
        .unwrap_or(CfgExpr::Invalid)
}

/// The C# expression of a cfg predicate: the atoms on the OS are checked at run time, the others
/// are those of the crate. `None` for an invalid predicate.
pub fn runtime_cs(expr: &CfgExpr, options: &CfgOptions) -> Option<String> {
    Some(match expr {
        CfgExpr::Invalid => return None,
        CfgExpr::Atom(atom) if is_os_atom(atom) => match atom {
            CfgAtom::Flag(flag) if flag.as_str() == "windows" => "Cfg.IsWindows()".to_string(),
            CfgAtom::Flag(_) => "Cfg.IsUnix()".to_string(),
            CfgAtom::KeyValue { value, .. } => match value.as_str() {
                "windows" => "Cfg.IsWindows()".to_string(),
                "unix" => "Cfg.IsUnix()".to_string(),
                "macos" => "Cfg.IsMacOS()".to_string(),
                "linux" => "Cfg.IsLinux()".to_string(),
                // an OS the C# output does not run on
                _ => "false".to_string(),
            },
        },
        CfgExpr::Atom(atom) => options.check_atom(atom).to_string(),
        CfgExpr::All(exprs) if exprs.is_empty() => "true".to_string(),
        CfgExpr::Any(exprs) if exprs.is_empty() => "false".to_string(),
        CfgExpr::All(exprs) => format!(
            "({})",
            exprs.iter().map(|x| runtime_cs(x, options)).collect::<Option<Vec<_>>>()?.join(" && ")
        ),
        CfgExpr::Any(exprs) => format!(
            "({})",
            exprs.iter().map(|x| runtime_cs(x, options)).collect::<Option<Vec<_>>>()?.join(" || ")
        ),
        CfgExpr::Not(expr) => format!("!{}", runtime_cs(expr, options)?),
    })
}

/// Whether the predicates of the arms of `cfg_select! { pred => arm, .. }` are on the OS.
pub fn cfg_select_mentions_os(tt: &ast::TokenTree) -> bool {
    let mut in_predicate = true;
    let mut elements = tt.token_trees_and_tokens().skip(1).peekable();
    while let Some(element) = elements.next() {
        match element {
            syntax::NodeOrToken::Token(token) => match token.kind() {
                SyntaxKind::FAT_ARROW => {
                    in_predicate = false;
                    // an arm in braces ends there, without a comma
                    if let Some(syntax::NodeOrToken::Node(arm)) = elements.peek()
                        && arm.l_curly_token().is_some()
                    {
                        elements.next();
                        in_predicate = true;
                    }
                }
                SyntaxKind::COMMA if !in_predicate => in_predicate = true,
                SyntaxKind::IDENT if in_predicate => {
                    if OS_FLAGS.contains(&token.text()) || OS_KEYS.contains(&token.text()) {
                        return true;
                    }
                }
                _ => {}
            },
            syntax::NodeOrToken::Node(tree) if in_predicate => {
                let found = (tree.syntax().descendants_with_tokens())
                    .filter_map(|x| x.into_token())
                    .any(|t| {
                        t.kind() == SyntaxKind::IDENT
                            && (OS_FLAGS.contains(&t.text()) || OS_KEYS.contains(&t.text()))
                    });
                if found {
                    return true;
                }
            }
            syntax::NodeOrToken::Node(_) => {}
        }
    }
    false
}

impl<'db> CodeGenerator<'db> {
    /// Reports the `#[cfg(..)]` and `#[cfg_attr(..)]` on the OS in the source of the module (its
    /// items, the bodies of its fns included), but not in the items that are not transpiled:
    /// those disabled by a cfg (`#[cfg(not(r2cs))]`) and the `r2cs_native` ones (in the source,
    /// or from r2cs-attrs.toml, which can also make them `r2cs_skip`).
    pub fn check_os_cfg_attrs(&self, module: hir::Module) {
        let Some(root) = self.eir_sem.module_items_root(module) else {
            return;
        };
        let options = module.krate(self.db).cfg(self.db);
        let file = module.definition_source(self.db).file_id;
        let mut preorder = root.preorder();
        while let Some(event) = preorder.next() {
            let WalkEvent::Enter(node) = event else { continue };
            if node == root {
                continue;
            }
            // the items that r2cs-attrs.toml makes `r2cs_skip` or `r2cs_native`
            if crate::codegen::injected_attrs::is_not_transpiled_source(file, node.text_range()) {
                preorder.skip_subtree();
                continue;
            }
            if ast::MacroRules::can_cast(node.kind()) || ast::MacroDef::can_cast(node.kind()) {
                preorder.skip_subtree();
                continue;
            }
            if let Some(owner) = ast::AnyHasAttrs::cast(node.clone())
                && !self.check_os_cfg_attrs_of(&owner, options)
            {
                preorder.skip_subtree();
                continue;
            }
            // `cfg_select!` in the place of items (those in expressions are reported where they
            // are expanded, in `macro_expansion`)
            if let Some(call) = ast::MacroCall::cast(node.clone())
                && (node.parent()).is_some_and(|p| {
                    ast::SourceFile::can_cast(p.kind())
                        || ast::ItemList::can_cast(p.kind())
                        || ast::AssocItemList::can_cast(p.kind())
                        || ast::ExternItemList::can_cast(p.kind())
                })
                && (call.path()).is_some_and(|p| p.syntax().text() == "cfg_select")
                && (call.token_tree()).is_some_and(|tt| cfg_select_mentions_os(&tt))
            {
                report("`cfg_select!`".to_string(), self.eir_sem.location(&call));
            }
            // an inline module (`mod m { .. }`) is checked as a module of its own
            if ast::Module::cast(node.clone()).is_some_and(|m| m.item_list().is_some()) {
                preorder.skip_subtree();
            }
        }
    }

    /// Reports the cfgs on the OS of the attributes; false if the node is not transpiled.
    fn check_os_cfg_attrs_of(&self, owner: &ast::AnyHasAttrs, options: &CfgOptions) -> bool {
        let mut transpiled = true;
        for attr in owner.attrs() {
            let Some(meta) = attr.meta() else { continue };
            match meta {
                ast::Meta::CfgMeta(meta) => {
                    let expr = (meta.cfg_predicate()).map(CfgExpr::parse_from_ast).unwrap_or(CfgExpr::Invalid);
                    match value_on_every_os(&expr, options) {
                        None if mentions_os(&expr) => self.report_os_cfg(&attr),
                        Some(false) => transpiled = false,
                        _ => {}
                    }
                }
                ast::Meta::CfgAttrMeta(meta) => {
                    let expr = (meta.cfg_predicate()).map(CfgExpr::parse_from_ast).unwrap_or(CfgExpr::Invalid);
                    match value_on_every_os(&expr, options) {
                        None if mentions_os(&expr) => self.report_os_cfg(&attr),
                        Some(false) => {}
                        _ => {
                            if meta.metas().any(|meta| meta.syntax().text() == "r2cs_native") {
                                transpiled = false;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        transpiled
    }

    fn report_os_cfg(&self, attr: &ast::Attr) {
        report(format!("`{}`", attr.syntax().text()), self.eir_sem.location(attr));
    }
}
