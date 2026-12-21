use crate::codegen::simple_extensions::*;
use crate::codegen::ty::{generic_types, ignored_trait};
use hir::HirDisplay;
use hir::db::HirDatabase;
use ra_internal::{DebugDisplay, TypeExt};
use std::ops::Not;

pub fn collect_assoc_type_params<'db>(
    param: hir::TypeParam,
    type_: hir::Type<'db>,
    db: &'db dyn HirDatabase,
) -> impl Iterator<Item = hir::Type<'db>> + 'db {
    let traits = param.trait_bounds_with_args(db);
    collect_assoc_type_params_impl(param, traits, type_, db)
}

/// The associated types of the given bounds of the type parameter (`where T: Deref` of a method),
/// on `type_` (the parameter in the environment where the bounds hold).
pub fn collect_assoc_type_params_of_bounds<'db>(
    param: hir::TypeParam,
    traits: Vec<(hir::Trait, Vec<hir::Type<'db>>)>,
    type_: hir::Type<'db>,
    db: &'db dyn HirDatabase,
) -> impl Iterator<Item = hir::Type<'db>> + 'db {
    collect_assoc_type_params_impl(param, traits, type_, db)
}

/// The associated types of the trait on its `Self` (`<Self as Trait>::Alias`), and their nested
/// associated types.
pub fn collect_own_assoc_types<'db>(
    trait_: hir::Trait,
    db: &'db dyn HirDatabase,
) -> impl Iterator<Item = hir::Type<'db>> + 'db {
    let def = hir::GenericDef::from(trait_);
    let params = generic_types(&def.params0(db)).collect::<Vec<_>>();
    let self_param = params[0];
    // the arguments of the trait other than `Self`, as in `trait_bounds_with_args`
    let identity = params.iter().skip(1).map(|x| x.ty(db)).collect();
    collect_assoc_type_params_impl(self_param, vec![(trait_, identity)], self_param.ty(db), db)
}

fn collect_assoc_type_params_impl<'db>(
    param: hir::TypeParam,
    traits: Vec<(hir::Trait, Vec<hir::Type<'db>>)>,
    outer_instance: hir::Type<'db>,
    db: &'db dyn HirDatabase,
) -> impl Iterator<Item = hir::Type<'db>> + 'db {
    let span = tracing::info_span!(
        "collect_assoc_type_params_impl",
        assoc_ty = %outer_instance.debug_display(db),
    );
    traits
        .into_iter()
        .filter(|&(trait_, _)| !ignored_trait(trait_, db))
        .flat_map(move |(trait_, args)| {
            trait_
                .assoc_types_for_cs(db)
                .into_iter()
                .map(move |alias| (alias, args.clone()))
        })
        .flat_map(move |(alias, args)| {
            let _scope = tracing::info_span!(
                parent: &span,
                "alias",
                alias = alias.name(db).as_str(),
            )
            .entered();
            let Some(instance) = outer_instance.normalize_assoc(db, &args, alias) else {
                let target = alias.module(db).krate(db).to_display_target(db);
                panic!("unable to resolve {alias:?} of {type}",
                       alias = alias.name(db).as_str(),
                       type = outer_instance.display(db, target),
                );
            };
            if let Some((param_instance, _, alias_instance)) = instance.as_associated_type()
                && param_instance == outer_instance
                && alias_instance == alias
            {
                let traits = param
                    .trait_bounds_of_nested_type_with_args(&instance, db)
                    .left()?;
                Some(
                    std::iter::once(instance.clone()).chain(
                        traits
                            .is_empty()
                            .not()
                            .then(|| {
                                Box::new(collect_assoc_type_params_impl(
                                    param, traits, instance, db,
                                ))
                                    as Box<dyn Iterator<Item = hir::Type<'db>> + 'db>
                            })
                            .into_iter()
                            .flatten(),
                    ),
                )
            } else {
                None
            }
        })
        .flatten()
}
