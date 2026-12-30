use crate::codegen::body::eir::LowerToEirCtx;
use crate::codegen::body::{EirSemantics, SyntheticInfo, SyntheticResolution, eir};
use crate::codegen::{item_exclusion, os_cfg};
use ide_db::FxHashMap;
use itertools::{Either, Itertools};
use std::iter;
use std::str::FromStr;
use syntax::{AstNode, NodeOrToken, SyntaxKind, SyntaxToken, T, TextRange, ast};

macro_rules! ___raw_code_expr_generator {
    (
        [$dollar: tt]
        [
            $(($field: ident: @$kind: ident = $key: ident))*
        ]
    ) => {
        ___raw_code_expr_generator!(
            @expand [$dollar]
            [ [] ]
            [ $(($field: @$kind = $key))* ]
        );
    };

    (
        @expand
        [$dollar: tt]
        [
            $([$($existing:tt)*])*
        ]
        [
            ($l_field: ident: @$l_kind: ident = $l_key: ident)
            $($rest:tt)*
        ]
    ) => {
        ___raw_code_expr_generator!(
            @expand [$dollar]
            [
                $([$($existing)* ($l_field: @$l_kind = $l_key)])*
                $([$($existing)* ($l_field: @$l_kind)])*
            ]
            [ $($rest)* ]
        );
    };
    (
        @expand
        [$dollar: tt]
        [
            $([
                $(($field: ident: @$kind: ident$( = $key: ident)?))*
            ])*
        ]
        []
    ) => {
        macro_rules! raw_code_expr {
            (@node) => { crate::codegen::body::eir::NodeInfo::None };
            (@node $dollar expr: expr) => { crate::codegen::body::eir::NodeInfo::Ast($dollar expr.into()) };

            (@flag) => { false };
            (@flag $dollar expr: expr) => { $dollar expr };

            $(
            (
                $($($key: $dollar $key:expr,)?)*
                $dollar( $dollar tt: tt )*
            ) => {
                crate::codegen::body::eir::Expr::from(new_eir_node!(crate::codegen::body::eir::RawCodeExpr {
                    code: fcode!($dollar($dollar tt)*),
                    $($field: raw_code_expr!(@$kind $($dollar $key)?),)*
                }))
            };
            )*
        }
    };
}

___raw_code_expr_generator!(
    [$]
    [
        (node_info: @node = node)
        (divergent: @flag = divergent)
    ]
);

impl<'g, 'db> LowerToEirCtx<'g, 'db> {
    pub(super) fn emit_expr_macro(&self, macro_expr: ast::MacroExpr) -> eir::Expr {
        let macro_call = &macro_expr.macro_call().unwrap();
        let Some(macro_) = self.eir_sem.resolve_macro_call(macro_call) else {
            panic!(
                "Unresolved macro call at {}",
                self.eir_sem.location(macro_call)
            )
        };
        let tt = macro_call.token_tree().unwrap();

        if Some(macro_) == self.eir_sem.lang_items.cfg_select() && os_cfg::cfg_select_mentions_os(&tt) {
            // expanded to the arm of the OS of the machine that transpiles, for the types
            os_cfg::report("`cfg_select!`", self.eir_sem.location(macro_call));
            self.inline_expr_macro(macro_expr, macro_call)
        } else if self.should_inline_macro(macro_call) {
            self.inline_expr_macro(macro_expr, macro_call)
        } else if Some(macro_) == self.eir_sem.lang_items.unreachable() {
            // the messages are the ones of Rust std
            let parser = &mut MacroParser::new(self.eir_sem, &tt);
            let message = if parser.is_end() {
                format_args_of_str(self, macro_call, "internal error: entered unreachable code")
            } else {
                let prefix = "internal error: entered unreachable code: ";
                parse_rest_as_format_args_with_prefix(self, macro_call, parser, prefix)
            };
            panic_expr(macro_expr, message)
        } else if let Some(text) = [
            (self.eir_sem.lang_items.unimplemented(), "not implemented"),
            (self.eir_sem.lang_items.todo(), "not yet implemented"),
        ]
        .into_iter()
        .find_map(|(m, text)| (m.is_some() && m == Some(macro_)).then_some(text))
        {
            // as `unreachable!`, with the messages of Rust std
            let parser = &mut MacroParser::new(self.eir_sem, &tt);
            let message = if parser.is_end() {
                format_args_of_str(self, macro_call, text)
            } else {
                parse_rest_as_format_args_with_prefix(self, macro_call, parser, &format!("{text}: "))
            };
            panic_expr(macro_expr, message)
        } else if Some(macro_) == self.eir_sem.lang_items.panic()
            || Some(macro_) == self.eir_sem.lang_items.core_panic()
        {
            let parser = &mut MacroParser::new(self.eir_sem, &tt);
            let message = if parser.is_end() {
                format_args_of_str(self, macro_call, "explicit panic")
            } else {
                parse_rest_as_format_args(self, macro_call, parser)
            };
            panic_expr(macro_expr, message)
        } else if Some(macro_) == self.eir_sem.lang_items.vec() {
            // let ty = (self.cg.sem.type_of_expr(expr)).unwrap_or_else(|| {
            //     panic!(
            //         "Unresolved macro call at {}",
            //         self.cg.expr_location_ast(expr)
            //     )
            // });
            //let (_vec, args) = ty.original().as_adt_with_args().unwrap();
            //let element_ty = { args }.swap_remove(0).unwrap();
            let mut parser = MacroParser::new(self.eir_sem, &tt);

            if let Some(first_expr) = parser.next_expr() {
                if parser.take_token(T![;]) {
                    //let count = parser.next_expr().unwrap();
                    panic!(
                        "Unsupported vec![T; N] call at {}",
                        self.eir_sem.location(macro_call)
                    )
                } else if parser.take_token(T![,]) || parser.is_end() {
                    let mut args = Vec::new();
                    args.push(self.lower(first_expr));

                    // the `,` after the first element is already taken by the condition above
                    while let Some(next_expr) = parser.next_expr() {
                        args.push(self.lower(next_expr));
                        if !parser.take_token(T![,]) {
                            break;
                        }
                    }

                    From::from(new_eir_node!(eir::VecListExpr {
                        elements: args.into(),
                        node_info: eir::NodeInfo::Ast(macro_expr),
                    }))
                } else {
                    panic!(
                        "Unsupported vec![] call at {}",
                        self.eir_sem.location(macro_call)
                    )
                }
            } else {
                From::from(new_eir_node!(eir::VecListExpr {
                    elements: eir_children![],
                    node_info: eir::NodeInfo::Ast(macro_expr),
                }))
            }
        } else if Some(macro_) == self.eir_sem.lang_items.pin() {
            let mut parser = MacroParser::new(self.eir_sem, &tt);
            let expr = self.lower(parser.next_expr().unwrap());
            From::from(new_eir_node!(eir::PinExpr {
                expr,
                node_info: eir::NodeInfo::Ast(macro_expr),
            }))
        } else if Some(macro_) == self.eir_sem.lang_items.format_args()
            || Some(macro_) == self.eir_sem.lang_items.format()
        {
            // NOTE: this might breaks execution order of each format args
            let mut args = parse_rest_as_format_args(
                self,
                macro_call,
                &mut MacroParser::new(self.eir_sem, &tt),
            );
            // the type of the expression (`String` of `format!`) is the one of the macro call
            args.as_mut().node_info = eir::NodeInfo::Ast(macro_expr);
            args.into()
        } else if Some(macro_) == self.eir_sem.lang_items.log_trace() {
            log_macro("trace", self, macro_expr, macro_call, tt)
        } else if Some(macro_) == self.eir_sem.lang_items.log_debug() {
            log_macro("debug", self, macro_expr, macro_call, tt)
        } else if Some(macro_) == self.eir_sem.lang_items.log_info() {
            log_macro("info", self, macro_expr, macro_call, tt)
        } else if Some(macro_) == self.eir_sem.lang_items.log_warn() {
            log_macro("warn", self, macro_expr, macro_call, tt)
        } else if Some(macro_) == self.eir_sem.lang_items.log_error() {
            log_macro("error", self, macro_expr, macro_call, tt)
        } else if Some(macro_) == self.eir_sem.lang_items.assert() {
            let parser = &mut MacroParser::new(self.eir_sem, &tt);
            let Some((condition, condition_text)) = parser.next_expr_with_text() else {
                panic!(
                    "Expected assert!() first argument to be a condition at {}",
                    self.eir_sem.location(macro_call)
                )
            };
            let message = if parser.take_token(T![,]) && !parser.is_end() {
                parse_rest_as_format_args(self, macro_call, parser)
            } else {
                // the message of Rust std: the condition as written
                let message = format!("assertion failed: {condition_text}");
                format_args_of_str(self, macro_call, &message)
            };
            From::from(new_eir_node!(eir::CallExpr {
                expr: raw_code_expr!("Asserts.assert"),
                arg_list: new_eir_node!(eir::ArgList {
                    args: eir_children![
                        self.lower(condition),
                        From::from(new_eir_node!(eir::ClosureExpr {
                            async_token: false,
                            param_list: new_eir_node!(eir::ParamList {
                                self_param: None,
                                params: eir_children![],
                                node_info: eir::NodeInfo::None,
                            }),
                            body: message.into(),
                            node_info: eir::NodeInfo::None,
                        })),
                    ],
                    node_info: eir::NodeInfo::None,
                }),
                node_info: eir::NodeInfo::Ast(macro_expr.into()),
            }))
        } else if Some(macro_) == self.eir_sem.lang_items.cfg() {
            // the atoms on the OS at run time, the others of the crate (see `os_cfg`)
            let krate = (self.eir_sem.krate_of(macro_call.syntax()))
                .unwrap_or_else(|| panic!("no crate of cfg! at {}", self.eir_sem.location(macro_call)));
            let expr = os_cfg::parse_cfg_macro_arg(&tt);
            let cs = os_cfg::runtime_cs(&expr, krate.cfg(self.eir_sem.db))
                .unwrap_or_else(|| panic!("Unsupported cfg expression: {} at {}", tt.syntax(), self.eir_sem.location(macro_call)));
            // a call, for the type of the expression (of `cfg!(..)`)
            From::from(new_eir_node!(eir::CallExpr {
                expr: raw_code_expr!("Cfg.Of"),
                arg_list: new_eir_node!(eir::ArgList {
                    args: eir_children![raw_code_expr!("{}", cs)],
                    node_info: eir::NodeInfo::None,
                }),
                node_info: eir::NodeInfo::Ast(macro_expr.into()),
            }))
        } else if Some(macro_) == self.eir_sem.lang_items.lazy_static() {
            // TODO? consider generating static initializer pattern?
            let parser = &mut MacroParser::new(self.eir_sem, &tt);

            let mut stmts: Vec<eir::Stmt> = vec![];

            while !parser.is_end() {
                assert!(parser.take_token(T![static]), "static expected");
                assert!(parser.take_token(T![ref]), "static ref expected");
                let ident = parser.take_token_value(T![ident]).expect("ident");
                assert!(parser.take_token(T![:]), "expected : after ident");
                // skip type
                let ty = parser
                    .next_type()
                    .expect("static ref ident: ty = expr; expected");
                assert!(parser.take_token(T![=]), "expected = after type");
                let expr = parser
                    .next_expr()
                    .expect("static ref ident: ty = expr; expected");
                let _semi = parser
                    .take_token_value(T![;])
                    .expect("static ref ident: ty = expr; expected");

                let name = self
                    .eir_sem
                    .descend_into_macros(ident)
                    .into_iter()
                    .find_map(|token| token.parent_ancestors().find_map(eir::Name::cast))
                    .expect("static ref ident: ty = expr; ident is not Name");

                stmts.push(From::from(new_eir_node!(eir::Static {
                    name,
                    body: self.lower(expr),
                    ty,
                    node_info: eir::NodeInfo::None,
                    place: macro_expr.syntax().clone(),
                })))
            }

            From::from(new_eir_node!(eir::MacroStmts {
                statements: stmts.into(),
                tail_expr: None,
                node_info: eir::NodeInfo::None,
            }))
        } else if Some(macro_) == self.eir_sem.lang_items.try_join() {
            let parser = &mut MacroParser::new(self.eir_sem, &tt);

            let mut exprs = vec![];
            while !parser.is_end() {
                let Some(expr) = parser.next_expr() else {
                    panic!("Expected expression");
                };
                exprs.push(self.lower(expr));
                if !parser.take_token(T![,]) && !parser.is_end() {
                    panic!("Expected comma at {}", self.eir_sem.location(macro_call));
                }
            }

            From::from(new_eir_node!(eir::AwaitExpr {
                expr: From::from(new_eir_node!(eir::CallExpr {
                    expr: raw_code_expr!("RustTask.TryJoin"),
                    arg_list: new_eir_node!(eir::ArgList {
                        args: exprs.into(),
                        node_info: eir::NodeInfo::None,
                    }),
                    node_info: eir::NodeInfo::None,
                })),
                node_info: eir::NodeInfo::Ast(macro_expr.into()),
            }))
        } else if macro_.kind(self.eir_sem.db) == hir::MacroKind::Declarative
            // the built-in macros that ra expands to a literal
            || (macro_.kind(self.eir_sem.db) == hir::MacroKind::DeclarativeBuiltIn
                && matches!(macro_.name(self.eir_sem.db).as_str(), "concat" | "stringify"))
        {
            // the other declarative macros are expanded, after the macros lowered above (`vec!`,
            // `format!`, ...), whose expansions use the internals of std
            self.inline_expr_macro(macro_expr, macro_call)
        } else {
            panic!(
                "unsupported macro {macro_path} at {loc}",
                macro_path = macro_call.path().unwrap().syntax().text(),
                loc = self.eir_sem.location(macro_call),
            );
        }
    }

    fn inline_expr_macro(&self, macro_expr: ast::MacroExpr, macro_call: &ast::MacroCall) -> eir::Expr {
        let expanded = self.eir_sem.expand_macro_call(macro_call).unwrap().value;
        if let Some(stmts) = ast::MacroStmts::cast(expanded.clone())
            && stmts.statements().next().is_none()
            && let Some(expr) = stmts.expr()
        {
            // only an expression (`cfg_select!`): usable as an expression
            self.lower(expr)
        } else if let Some(stmts) = ast::MacroStmts::cast(expanded.clone()) {
            From::from(new_eir_node!(eir::MacroStmts {
                statements: self.lower(stmts.statements()),
                tail_expr: self.lower(stmts.expr()),
                node_info: eir::NodeInfo::Ast(macro_expr),
            }))
        } else if let Some(expr) = ast::Expr::cast(expanded.clone()) {
            self.lower(expr)
        } else {
            panic!("{:?} at {}", expanded, self.eir_sem.location(macro_call))
        }
    }

    pub(super) fn expand_pat_macro(&self, macro_expr: ast::MacroPat) -> eir::Pat {
        let macro_call = &macro_expr.macro_call().unwrap();
        let is_declarative = (self.eir_sem.resolve_macro_call(macro_call))
            .is_some_and(|m| m.kind(self.eir_sem.db) == hir::MacroKind::Declarative);

        // no pattern macro has a lowering of its own
        if is_declarative || self.should_inline_macro(macro_call) {
            // Macro that expands
            let expanded = self.eir_sem.expand_macro_call(macro_call).unwrap().value;
            if let Some(expr) = ast::Pat::cast(expanded.clone()) {
                self.lower(expr)
            } else {
                panic!("{:?} at {}", expanded, self.eir_sem.location(macro_call))
            }
        } else {
            panic!(
                "unsupported macro {macro_path} at {loc}",
                macro_path = macro_call.path().unwrap().syntax().text(),
                loc = self.eir_sem.location(macro_call),
            );
        }
    }

    pub(super) fn should_inline_macro(&self, macro_call: &ast::MacroCall) -> bool {
        let Some(macro_) = self.eir_sem.resolve_macro_call(macro_call) else {
            panic!(
                "Unresolved macro call at {}",
                self.eir_sem.location(macro_call)
            )
        };
        let is_inline = item_exclusion::has_attr(macro_, "r2cs_inline", self.eir_sem.db);
        Some(macro_) == self.eir_sem.lang_items.matches()
            || Some(macro_) == self.eir_sem.lang_items.ready()
            || Some(macro_) == self.eir_sem.lang_items.write()
            // expanded to a string literal
            || Some(macro_) == self.eir_sem.lang_items.stringify()
            // expanded to the arm of the cfg (of the machine that transpiles)
            || Some(macro_) == self.eir_sem.lang_items.cfg_select()
            || is_inline
    }
}

const LOG_LEVELS: [&str; 6] = ["off", "error", "warn", "info", "debug", "trace"];

fn log_level_rank(level: &str) -> usize {
    LOG_LEVELS.iter().position(|&l| l == level).unwrap()
}

/// `log::STATIC_MAX_LEVEL`: `release_max_level_*` without `debug_assertions`, else `max_level_*`,
/// the least verbose one if more than one is on, and `trace` without any.
fn static_max_log_level(log_crate: hir::Crate, db: &dyn hir::db::HirDatabase) -> usize {
    let cfg = log_crate.cfg(db);
    let features = cfg.get_cfg_values("feature").map(|f| f.as_str().to_owned()).collect::<Vec<_>>();
    let debug = cfg.get_cfg_keys().any(|key| key.as_str() == "debug_assertions");
    let max_of = |prefix: &str| {
        (LOG_LEVELS.iter().enumerate())
            .find(|(_, level)| features.iter().any(|f| *f == format!("{prefix}{level}")))
            .map(|(rank, _)| rank)
    };
    (if debug { None } else { max_of("release_max_level_") })
        .or_else(|| max_of("max_level_"))
        .unwrap_or(log_level_rank("trace"))
}

fn log_macro(
    level: &str,
    ctx: &LowerToEirCtx,
    macro_expr: ast::MacroExpr,
    macro_call: &ast::MacroCall,
    tt: ast::TokenTree,
) -> eir::Expr {
    // above the static max level of the log crate (its `max_level_*` features), the macro does
    // nothing and evaluates none of its arguments
    if let Some(macro_) = ctx.eir_sem.resolve_macro_call(macro_call)
        && log_level_rank(level)
            > static_max_log_level(hir::HasCrate::krate(&macro_, ctx.eir_sem.db), ctx.eir_sem.db)
    {
        return From::from(new_eir_node!(eir::MacroStmts {
            statements: eir_children![],
            tail_expr: None,
            node_info: eir::NodeInfo::None,
        }));
    }
    let mut parser = MacroParser::new(ctx.eir_sem, &tt);

    while !parser
        .peek()
        .is_some_and(|x| x.as_token().is_some_and(|x| x.kind() == SyntaxKind::STRING))
    {
        // kv
        tracing::trace!("parsing kv with {:?}", parser.peek());
        assert!(
            parser
                .next()
                .is_some_and(|x| x.as_token().is_some_and(|x| x.kind() == SyntaxKind::IDENT)),
            "not ident at {}",
            ctx.eir_sem.location(parser.peek().unwrap())
        );
        assert!(
            parser
                .next()
                .is_some_and(|x| x.as_token().is_some_and(|x| x.kind() == SyntaxKind::EQ)),
            "not eq at {}",
            ctx.eir_sem.location(parser.peek().unwrap())
        );
        parser.next_expr();
        assert!(
            parser.next().is_some_and(|x| {
                x.as_token()
                    .is_some_and(|x| x.kind() == SyntaxKind::SEMICOLON)
            }),
            "not SEMI at {}",
            ctx.eir_sem.location(parser.peek().unwrap())
        );
    }

    From::from(new_eir_node!(eir::CallExpr {
        expr: raw_code_expr!("Logging.{level}"),
        arg_list: new_eir_node!(eir::ArgList {
            args: eir_children![{
                // Logging takes an interpolated string handler, which skips the arguments when
                // the level is disabled, like the log crate
                let mut message = parse_rest_as_format_args(ctx, macro_call, &mut parser);
                message.as_mut().handler = true;
                message.into()
            }],
            node_info: eir::NodeInfo::None,
        }),
        node_info: eir::NodeInfo::Ast(macro_expr.into()),
    }))
}

type TokenTreeElement = NodeOrToken<ast::TokenTree, SyntaxToken>;

#[derive(Clone)]
struct MacroParser<'g, 'db, I: Iterator<Item = TokenTreeElement>> {
    cg: &'g EirSemantics<'db>,
    #[allow(dead_code)]
    surrounding: SyntaxToken,
    iterator: iter::Peekable<I>,
}

impl<'g, 'db> MacroParser<'g, 'db, std::vec::IntoIter<TokenTreeElement>> {
    pub fn new(
        cg: &'g EirSemantics<'db>,
        token: &ast::TokenTree,
    ) -> MacroParser<'g, 'db, impl Iterator<Item = TokenTreeElement> + Clone> {
        let mut iterator = token
            .syntax()
            .children_with_tokens()
            .filter_map(|not| match not {
                NodeOrToken::Node(node) => ast::TokenTree::cast(node).map(NodeOrToken::Node),
                NodeOrToken::Token(t) => Some(NodeOrToken::Token(t)),
            })
            .filter(|x| {
                x.as_token()
                    .is_none_or(|t| !matches!(t.kind(), SyntaxKind::WHITESPACE))
            })
            .peekable();
        MacroParser {
            cg,
            surrounding: iterator.next().unwrap().into_token().unwrap(),
            iterator,
        }
    }
}

impl<'g, 'db, I: Iterator<Item = TokenTreeElement>> MacroParser<'g, 'db, I> {
    pub fn next(&mut self) -> Option<TokenTreeElement> {
        if self.is_end() {
            None
        } else {
            self.iterator.next()
        }
    }

    pub fn peek(&mut self) -> Option<&TokenTreeElement> {
        if self.is_end() {
            None
        } else {
            self.iterator.peek()
        }
    }

    pub fn is_end(&mut self) -> bool {
        // a group such as `(a + b)` is a node, not the end
        match self.iterator.peek() {
            None => true,
            Some(NodeOrToken::Node(_)) => false,
            Some(NodeOrToken::Token(token)) => matches!(token.kind(), T!(')') | T!(']') | T!('}')),
        }
    }

    pub fn take_token(&mut self, kind: SyntaxKind) -> bool {
        self.take_token_value(kind).is_some()
    }

    pub fn take_token_value(&mut self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.iterator
            .next_if_map_mut(|t| t.as_token().filter(|token| token.kind() == kind).cloned())
    }

    pub fn next_expr(&mut self) -> Option<ast::Expr> {
        self.next_expr_with_text().map(|(expr, _)| expr)
    }

    /// The next expression, and its source text with whitespace runs collapsed into one space,
    /// like `stringify!`.
    pub fn next_expr_with_text(&mut self) -> Option<(ast::Expr, String)> {
        fn range(element: &TokenTreeElement) -> TextRange {
            match element {
                NodeOrToken::Node(node) => node.syntax().text_range(),
                NodeOrToken::Token(token) => token.text_range(),
            }
        }

        let first = self.next()?;
        let last = (self.iterator)
            .peeking_take_while(|x| {
                x.as_token().is_none_or(|t| {
                    !matches!(
                        t.kind(),
                        T!(=>) | T!(,) | T!(;) | T!(')') | T!(']') | T!('}')
                    )
                })
            })
            .last();
        let range = range(&first).cover(range(last.as_ref().unwrap_or(&first)));
        let tree = self.surrounding.parent().unwrap();
        let text = tree
            .text()
            .slice(range - tree.text_range().start())
            .to_string();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        Some((self.descend_to_token(first, last)?, text))
    }

    pub fn next_type(&mut self) -> Option<ast::Type> {
        let first = self.next()?;
        let mut angle_nest = 0;
        let last = (self.iterator)
            .peeking_take_while(|x| {
                if let TokenTreeElement::Token(t) = x {
                    match t.kind() {
                        T![<] => {
                            angle_nest += 1;
                            return true;
                        }
                        T![>] => {
                            assert!(angle_nest > 0);
                            angle_nest -= 1;
                            return true;
                        }
                        T![>>] => {
                            assert!(angle_nest > 1, "token splitting not supported");
                            angle_nest -= 2;
                            return true;
                        }
                        _ => {}
                    }
                }
                if angle_nest != 0 {
                    return true;
                }

                match x {
                    TokenTreeElement::Node(n) if n.l_curly_token().is_some() => false,
                    TokenTreeElement::Node(n) if n.l_brack_token().is_some() => false,
                    TokenTreeElement::Token(t) => match t.kind() {
                        T![=>]
                        | T![,]
                        | T![=]
                        | T![|]
                        | T![;]
                        | T![:]
                        | T![>]
                        | T![>>]
                        | T!['[']
                        | T!['{']
                        | T![as]
                        | T![where] => false,
                        _ => true,
                    },
                    _ => true,
                }
            })
            .last();
        self.descend_to_token(first, last)
    }

    fn descend_to_token<T: AstNode>(
        &self,
        first: TokenTreeElement,
        last: Option<TokenTreeElement>,
    ) -> Option<T> {
        let first_token = first_token(first.clone());
        // a single group such as `(a, b)` ends with its `)`, not with the first token
        let last_token = last_token(last.unwrap_or(first));
        let first_descenders = self.cg.descend_into_macros(first_token.clone());
        let last_descenders = &self.cg.descend_into_macros(last_token.clone());
        let candidates = || {
            (first_descenders.iter()).filter_map(|tok| {
                tok.parent_ancestors()
                    .filter(|x| last_descenders.contains(&x.last_token().unwrap()))
                    .find_map(T::cast)
            })
        };
        // the tokens of a proc macro's output that it made itself (not from its input) all have
        // the span of the call, so each maps to all of them (`other` in
        // `format_args!("{0}", other)` of serde_repr): take the node with the same text
        let range = first_token.text_range().cover(last_token.text_range());
        let tree = self.surrounding.parent().unwrap();
        let text = tree.text().slice(range - tree.text_range().start()).to_string();
        let without_whitespace = |s: &str| s.split_whitespace().collect::<String>();
        let text = without_whitespace(&text);
        candidates()
            .find(|node| without_whitespace(&node.syntax().text().to_string()) == text)
            .or_else(|| candidates().next())
    }
}

impl<'g, 'db, I: Iterator<Item = TokenTreeElement>> MacroParser<'g, 'db, I>
where
    Self: Clone,
{
    pub fn take_look_ahead<F, R>(&mut self, f: F) -> Option<R>
    where
        F: FnOnce(&mut Self) -> Option<R>,
    {
        let backup = self.clone();
        f(self).or_else(|| {
            *self = backup;
            None
        })
    }
}

fn first_token(element: TokenTreeElement) -> SyntaxToken {
    match element {
        NodeOrToken::Node(n) => n.syntax().first_token().unwrap(),
        NodeOrToken::Token(t) => t,
    }
}

fn last_token(element: TokenTreeElement) -> SyntaxToken {
    match element {
        NodeOrToken::Node(n) => n.syntax().last_token().unwrap(),
        NodeOrToken::Token(t) => t,
    }
}

#[derive(Debug)]
enum FormatSegment<'a> {
    Literal(&'a str),
    Braces(char),
    Placeholder(Either<u64, &'a str>, &'a str),
}

fn panic_expr(macro_expr: ast::MacroExpr, message: eir::FormatArgsExpr) -> eir::Expr {
    From::from(new_eir_node!(eir::PanicExpr {
        message: message.into(),
        kind: eir::PanicKind::Message,
        node_info: eir::NodeInfo::Ast(macro_expr),
    }))
}

/// The format args that formats to `text` as is.
fn format_args_of_str(
    ctx: &LowerToEirCtx,
    macro_call: &ast::MacroCall,
    text: &str,
) -> eir::FormatArgsExpr {
    let format = text.replace('{', "{{").replace('}', "}}");
    let segments = parse_format_string(&format).unwrap();
    emit_format_args_to_string(ctx, macro_call, &segments, vec![], FxHashMap::default())
}

fn parse_rest_as_format_args(
    ctx: &LowerToEirCtx,
    macro_call: &ast::MacroCall,
    parser: &mut MacroParser<impl Iterator<Item = TokenTreeElement> + Clone>,
) -> eir::FormatArgsExpr {
    parse_rest_as_format_args_with_prefix(ctx, macro_call, parser, "")
}

/// `prefix` is put before the format string, so it must not have `{` or `}`.
fn parse_rest_as_format_args_with_prefix(
    ctx: &LowerToEirCtx,
    macro_call: &ast::MacroCall,
    parser: &mut MacroParser<impl Iterator<Item = TokenTreeElement> + Clone>,
    prefix: &str,
) -> eir::FormatArgsExpr {
    // read from the token, not from the expansion: `panic!("{}", x)` expands to
    // `panic_display(&x)`, where the format string is gone
    let format = if let Some(token) = parser.take_token_value(SyntaxKind::STRING)
        && let Some(s) = <ast::String as syntax::AstToken>::cast(token)
        && let Ok(format) = s.value()
    {
        format!("{prefix}{format}")
    } else {
        panic!(
            "Expected format_args!() first argument to be a literal at {}",
            ctx.eir_sem.location(macro_call)
        )
    };

    let (exprs, named_exprs) = parse_format_args_params(ctx, macro_call, parser);

    let Some(segments) = parse_format_string(&format) else {
        panic!(
            "Invalid format string at {}",
            ctx.eir_sem.location(macro_call)
        )
    };

    emit_format_args_to_string(ctx, macro_call, &segments, exprs, named_exprs)
}

fn parse_format_string(format: &str) -> Option<Vec<FormatSegment<'_>>> {
    let mut rest = format;
    let mut segments = vec![];
    let mut unnamed_index = 0;

    while let Some(position) = rest.find(['{', '}']) {
        if position != 0 {
            segments.push(FormatSegment::Literal(&rest[..position]));
            rest = &rest[position..];
        }
        // '{{' or '}}' => it's escaped
        if rest.as_bytes().get(1) == Some(&rest.as_bytes()[0]) {
            segments.push(FormatSegment::Braces(rest.as_bytes()[0] as char));
            rest = &rest[2..];
            continue;
        }
        if rest.as_bytes()[0] == b'}' {
            return None;
        }

        let colon_or_bracket = rest.find(['}', ':'])?;

        let variable = &rest[1..colon_or_bracket];
        let format_string;
        if rest.as_bytes()[colon_or_bracket] == b'}' {
            format_string = "";
            rest = &rest[colon_or_bracket + 1..];
        } else {
            let bracket = rest.find(['}'])?;
            format_string = &rest[(colon_or_bracket + 1)..bracket];
            rest = &rest[bracket + 1..];
        }

        if let Ok(num) = u64::from_str(variable) {
            segments.push(FormatSegment::Placeholder(Either::Left(num), format_string));
        } else if variable.is_empty() {
            segments.push(FormatSegment::Placeholder(
                Either::Left(unnamed_index),
                format_string,
            ));
            unnamed_index += 1;
        } else {
            segments.push(FormatSegment::Placeholder(
                Either::Right(variable),
                format_string,
            ));
        }
    }
    if !rest.is_empty() {
        segments.push(FormatSegment::Literal(rest));
    }

    Some(segments)
}

fn parse_format_args_params(
    ctx: &LowerToEirCtx,
    macro_call: &ast::MacroCall,
    parser: &mut MacroParser<impl Iterator<Item = TokenTreeElement> + Clone>,
) -> (Vec<eir::Expr>, FxHashMap<String, eir::Expr>) {
    let mut exprs = vec![];
    let mut named_exprs = FxHashMap::default();

    while parser.take_token(T![,]) && !parser.is_end() {
        if let Some(ident) = parser.take_look_ahead(|p| {
            if let Some(ident) = p.take_token_value(T![ident])
                && let Some(_eq) = p.take_token_value(T![=])
            {
                Some(ident)
            } else {
                None
            }
        }) {
            // ident =
            let Some(expr) = parser.next_expr() else {
                panic!(
                    "expected expression but not after '{ident} =' at {}",
                    ctx.eir_sem.location(macro_call)
                );
            };

            named_exprs.insert(ident.text().to_owned(), ctx.lower(expr));
        } else {
            // simple expr
            let token = { parser.clone() }.next();
            let Some(expr) = parser.next_expr() else {
                panic!(
                    "expected expression but not at {} ({token:?})",
                    ctx.eir_sem.location(macro_call)
                );
            };
            exprs.push(ctx.lower(expr));
        }
    }

    (exprs, named_exprs)
}

fn emit_format_args_to_string(
    ctx: &LowerToEirCtx,
    macro_call: &ast::MacroCall,
    segments: &[FormatSegment],
    exprs: Vec<eir::Expr>,
    named_exprs: FxHashMap<String, eir::Expr>,
) -> eir::FormatArgsExpr {
    let mut result = vec![];
    for segment in segments {
        match segment {
            FormatSegment::Literal(literal) => {
                result.push(eir::FormatArgsSegment::Literal(literal.to_string()));
            }
            &FormatSegment::Braces(c) => {
                // C# also uses '{' '}'
                result.push(eir::FormatArgsSegment::Braces(c));
            }
            &FormatSegment::Placeholder(var, f) => {
                // display
                let expr = match var {
                    Either::Left(i) => exprs[i as usize].clone(),
                    Either::Right(name) => named_exprs.get(name).cloned().unwrap_or_else(|| {
                        // implicit capture `{name}`: resolve the name in the scope of the macro call
                        let resolution =
                            ctx.eir_sem.resolve_name_in_scope(macro_call.syntax(), name);
                        let path = ctx.eir_sem.new_synthetic(SyntheticInfo {
                            origin: Some(macro_call.syntax().clone()),
                            resolution: resolution.map(|r| SyntheticResolution::Path(r, None)),
                            ..Default::default()
                        });
                        From::from(new_eir_node!(eir::PathExpr {
                            path: eir::Path::Synthetic(path),
                            node_info: eir::NodeInfo::None,
                        }))
                    }),
                };

                let formatter = match f {
                    "" => eir::BuiltinItem::DisplayStr,
                    "?" => eir::BuiltinItem::DebugStr,
                    _ => panic!(
                        "Unsupported format specifier: {f} at {}",
                        ctx.eir_sem.location(macro_call)
                    ),
                };

                let _ = formatter;
                result.push(eir::FormatArgsSegment::Expr(From::from(new_eir_node!(
                    eir::CallExpr {
                        expr: From::from(new_eir_node!(eir::PathExpr {
                            path: eir::Path::BuiltinItem(formatter),
                            node_info: eir::NodeInfo::None,
                        })),
                        arg_list: new_eir_node!(eir::ArgList {
                            args: eir_children![expr],
                            node_info: eir::NodeInfo::None,
                        }),
                        node_info: eir::NodeInfo::None,
                    }
                ))));
            }
        }
    }

    new_eir_node!(eir::FormatArgsExpr {
        segments: result.into(),
        handler: false,
        node_info: eir::NodeInfo::None,
    })
}
