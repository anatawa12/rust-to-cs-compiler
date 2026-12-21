use crate::internal::TyFromType;
use hir_def::GenericParamId;
use hir_ty::Span;
use either::Either;
use hir_ty::db::HirDatabase;
use hir_ty::method_resolution::TraitImpls;
use hir_ty::next_solver::infer::DbInternerInferExt;
use hir_ty::next_solver::infer::traits::{Obligation, ObligationCause};
use hir_ty::next_solver::obligation_ctxt::ObligationCtxt;
use hir_ty::next_solver::{AnyImplId, DbInterner, GenericArg, GenericArgs, SolverDefId, TraitRef};
use rustc_type_ir::inherent::GenericArg as _;
use rustc_type_ir::{Interner, TypeVisitableExt, TypingMode};

/// How a trait obligation `args[0]: Trait<args[1..]>` is proven.
#[derive(Debug)]
pub enum TraitSelection<'db> {
    /// By an impl block, with the given values of the impl's type parameters (in declaration
    /// order, lifetimes and consts are skipped).
    Impl {
        impl_: hir::Impl,
        args: Vec<hir::Type<'db>>,
    },
    /// No impl block applies: it is proven by a where clause of the owner of the types, or it is
    /// built into the compiler (closures, `dyn Trait`, `Sized`, ...), or it does not hold.
    NoImpl,
    /// More than one impl block applies.
    Ambiguous,
}

/// Selects the impl block that proves `args[0]: trait_<args[1..]>` in the environment of the
/// owner of `args[0]`.
///
/// `args` are the type arguments of the trait, `Self` first; lifetimes are inferred.
pub fn select_trait_impl<'db>(
    db: &'db dyn HirDatabase,
    trait_: hir::Trait,
    args: &[hir::Type<'db>],
) -> TraitSelection<'db> {
    let env = args[0].env(db);
    let interner = DbInterner::new_with(db, env.krate);
    let trait_id: hir_def::TraitId = trait_.into();

    let mut found = None;
    for impl_ in impls_for_trait(db, trait_, &args[0]) {
        let impl_id = AnyImplId::from(impl_);
        // opaque types (`impl Trait`) stay opaque: in C# they are the types of their bounds, and
        // revealing them gives the hidden types, which may not be inferred
        let infcx = interner.infer_ctxt().build(TypingMode::non_body_analysis());

        let mut type_args = args.iter();
        let goal_args = GenericArgs::for_item(interner, SolverDefId::TraitId(trait_id), |_, id, _, _| {
            match id {
                GenericParamId::TypeParamId(_) => {
                    GenericArg::from(type_args.next().expect("too few trait args").ns_ty().skip_binder())
                }
                _ => infcx.var_for_def(id, Span::Dummy),
            }
        });
        let goal = TraitRef::new_from_args(interner, trait_id.into(), goal_args);

        let impl_def: SolverDefId<'db> = match impl_id {
            AnyImplId::ImplId(id) => SolverDefId::ImplId(id),
            AnyImplId::BuiltinDeriveImplId(id) => SolverDefId::BuiltinDeriveImplId(id),
        };
        let impl_args = infcx.fresh_args_for_item(Span::Dummy, impl_def);
        let impl_trait_ref = interner
            .impl_trait_ref(impl_id)
            .instantiate(interner, impl_args)
            .skip_norm_wip();

        let mut ocx = ObligationCtxt::new(&infcx);
        let cause = ObligationCause::dummy();
        if ocx.eq(&cause, env.param_env, impl_trait_ref, goal).is_err() {
            continue;
        }
        for clause in interner.predicates_of(impl_def).iter_instantiated(interner, impl_args) {
            ocx.register_obligation(Obligation::new(
                interner,
                cause.clone(),
                env.param_env,
                clause.skip_norm_wip(),
            ));
        }
        if !ocx.evaluate_obligations_error_on_ambiguity().is_empty() {
            continue;
        }

        let impl_args = infcx.resolve_vars_if_possible(impl_args);
        let types = impl_args
            .iter()
            .filter_map(|arg| arg.as_type())
            .collect::<Vec<_>>();
        if types.iter().any(|ty| ty.has_non_region_infer()) {
            // the impl does not determine all of its type parameters from the trait ref
            return TraitSelection::Ambiguous;
        }
        if found.is_some() {
            return TraitSelection::Ambiguous;
        }
        found = Some(TraitSelection::Impl {
            impl_,
            args: types.into_iter().map(|ty| args[0].derived(ty)).collect(),
        });
    }

    found.unwrap_or(TraitSelection::NoImpl)
}

/// `hir::Impl::all_for_trait`, with the impls in the blocks around the self type: hir looks only in
/// the blocks around the trait, which misses `impl Visitor for V` of a `struct V` in a function.
fn impls_for_trait<'db>(
    db: &'db dyn HirDatabase,
    trait_: hir::Trait,
    self_ty: &hir::Type<'db>,
) -> Vec<hir::Impl> {
    let mut all = hir::Impl::all_for_trait(db, trait_);
    let Some(adt) = self_ty.strip_references().as_adt() else {
        return all;
    };
    let module: hir_def::ModuleId = adt.module(db).into();
    let trait_id: hir_def::TraitId = trait_.into();
    for block in std::iter::successors(module.block(db), |block| block.module(db).block(db)) {
        if let Some(impls) = TraitImpls::for_block(db, block) {
            impls.for_trait(trait_id, |impls| match impls {
                Either::Left(impls) => all.extend(impls.iter().copied().map(hir::Impl::from)),
                Either::Right(impls) => all.extend(impls.iter().copied().map(hir::Impl::from)),
            });
        }
    }
    all.sort_by_key(|impl_| format!("{impl_:?}"));
    all.dedup();
    all
}
