use crate::codegen::CodeGenerator;
use crate::codegen::body::eir;
use crate::codegen::body::eir::{BlockExpr, ChildrenContainer, EirNode, ElseBranch, Expr};
use crate::new_eir_node;

trait ReplaceDefault {
    fn replace_default() -> Self;
}

impl ReplaceDefault for eir::Expr {
    fn replace_default() -> Self {
        eir::Expr::from(new_eir_node!(eir::RawCodeExpr {
            code: code!(""),
            divergent: false,
            node_info: eir::NodeInfo::None
        }))
    }
}

impl ReplaceDefault for eir::Pat {
    fn replace_default() -> Self {
        eir::Pat::from(new_eir_node!(eir::WildcardPat {
            node_info: eir::NodeInfo::None
        }))
    }
}

impl ReplaceDefault for eir::Stmt {
    fn replace_default() -> Self {
        eir::Stmt::from(new_eir_node!(eir::ExprStmt {
            expr: eir::Expr::from(new_eir_node!(eir::RawCodeExpr {
                code: code!(""),
                divergent: false,
                node_info: eir::NodeInfo::None,
            })),
            node_info: eir::NodeInfo::None,
        }))
    }
}

impl<T> ReplaceDefault for ChildrenContainer<T> {
    fn replace_default() -> Self {
        vec![].into()
    }
}

macro_rules! replace_node {
    ($expr: ident as $casted: pat = $inner: expr) => {{
        #[allow(irrefutable_let_patterns)]
        let $casted = std::mem::replace(
            $expr,
            crate::codegen::body::transformer::ReplaceDefault::replace_default(),
        ) else {
            panic!("")
        };
        *$expr = $inner;
    }};
}

macro_rules! def_transformer {
    (
        $(#[$meta: meta])*
        $vis: vis struct $name: ident;
    ) => {
        $(#[$meta])*
        $vis struct $name<'a, 'db> {
            cg: &'a crate::codegen::CodeGenerator<'db>,
        }

        impl<'g, 'db> std::ops::Deref for $name<'g, 'db> {
            type Target = crate::codegen::CodeGenerator<'db>;

            fn deref(&self) -> &Self::Target {
                self.cg
            }
        }

        impl<'g, 'db> $name<'g, 'db> {
            pub fn new(cg: &'g crate::codegen::CodeGenerator<'db>) -> Self {
                Self { cg }
            }
        }

    };
}

fn take_eir<T: ReplaceDefault>(value: &mut T) -> T {
    std::mem::replace(value, ReplaceDefault::replace_default())
}

/// Whether the block-like expression needs to be emitted as statements, because C# has no
/// expression form of it: a branch has statements, or ends with `return`, `continue` or a
/// divergent raw code or panic (`throw`) (`x = return ..` cannot be written), or with a
/// block-like expression that needs it (`{ if c { a } else { let x = ..; b } }`).
///
/// Unlabeled `break` is not included: unlabeled `break` in a C# switch statement exits the switch.
fn needs_statement_form(expr: &Expr) -> bool {
    fn block_needs_statement_form(block: &BlockExpr) -> bool {
        block.statements().next().is_some()
            || block.tail_expr().is_some_and(|tail| is_divergent_tail(tail) || needs_statement_form(tail))
    }
    match expr {
        // async blocks etc. are expressions (lambdas) in C#
        Expr::BlockExpr(block)
            if matches!(block.modifier(), None | Some(eir::BlockModifier::Unsafe)) =>
        {
            block_needs_statement_form(block)
        }
        // `do { .. } while (false)`
        Expr::BlockExpr(block) if matches!(block.modifier(), Some(eir::BlockModifier::Label(_))) => true,
        Expr::IfExpr(if_expr) => {
            let mut if_expr = if_expr;
            loop {
                if block_needs_statement_form(if_expr.then_branch()) {
                    return true;
                }
                match if_expr.else_branch() {
                    Some(ElseBranch::IfExpr(else_if_expr)) => if_expr = else_if_expr,
                    Some(ElseBranch::Block(block)) => {
                        return block_needs_statement_form(block);
                    }
                    None => break false,
                }
            }
        }
        Expr::MatchExpr(match_expr) => match_expr
            .match_arm_list()
            .arms()
            .any(|arm| needs_statement_form(arm.expr()) || is_divergent_tail(arm.expr())),
        Expr::TryCatchExpr(_) => true,
        _ => false,
    }
}

/// Whether the expression at the end of a branch leaves the branch without a value, so that it
/// is kept as is instead of being assigned or returned.
fn is_divergent_tail(expr: &Expr) -> bool {
    match expr {
        Expr::ReturnExpr(_) | Expr::ContinueExpr(_) => true,
        // out of a labeled block
        Expr::BreakExpr(e) => e.lifetime().is_some(),
        Expr::RawCodeExpr(raw) => raw.divergent(),
        Expr::PanicExpr(_) => true,
        _ => false,
    }
}

mod block_expr;
mod drop_scopes;
mod expand_macro_like_functions;
mod hoist_statement_forms;
pub(crate) mod implicit_returns;
mod label_breaks;
mod match_or_pattern_definition;
mod option_closures;
mod serde_visit_map;
mod skipped_fields;
mod skipped_variants;
mod try_to_match;
mod results;

pub fn transform(cg: &CodeGenerator, node: &mut impl EirNode) {
    macro_rules! accept {
        ($($path: ident)::+) => {
            let std::ops::ControlFlow::Continue(()) = node.accept_mut(&mut $($path)::+::new(cg));
        };
    }

    accept!(skipped_variants::SkippedVariants);
    accept!(skipped_fields::SkippedFields);
    accept!(serde_visit_map::SerdeVisitMap);
    accept!(option_closures::OptionClosures);
    accept!(results::Results);
    accept!(drop_scopes::DropScopes);
    accept!(try_to_match::TryToMatch);
    accept!(hoist_statement_forms::HoistStatementForms);
    accept!(implicit_returns::ImplicitReturns);
    accept!(expand_macro_like_functions::ExpandMacroLikeFunctions);
    accept!(block_expr::ExpandBlockExpr);
    accept!(label_breaks::LabelBreaks);

    accept!(match_or_pattern_definition::MatchOrPatternDefinitions);
}
