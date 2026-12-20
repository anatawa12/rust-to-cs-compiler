use crate::codegen::CodeGenerator;
use crate::codegen::ty::{generic_types, includes_type_in_type};
use hir::db::HirDatabase;
use itertools::Either;
use ra_internal::*;
use std::ops::Not;
use tracing::trace;

use crate::codegen::simple_extensions::*;
use crate::codegen::ty::trait_assoc_types::collect_assoc_type_params;
pub use hir::MethodViolation as MethodViolationCode;
use hir::{HasContainer, HasCrate, sym};

impl<'db> CodeGenerator<'db> {
    pub fn with_self_in_cs(&self, trait_: hir::Trait) -> bool {
        if let Some(violations) = dyn_compatibility_all_violations_alt(trait_, self.db)
            && !violations.iter().all(|v| self.allowed_violation(v))
        {
            return true;
        }

        false
    }

    fn allowed_violation(&self, v: &DynCompatibilityViolation) -> bool {
        match v {
            DynCompatibilityViolation::SizedSelf => true, // interfaces are sized
            DynCompatibilityViolation::SelfReferential => false,
            DynCompatibilityViolation::Method(_f, v) => match v {
                MethodViolationCode::Generic => true, // Generic interface method is native in C#
                MethodViolationCode::ReferencesImplTraitInTrait => true, // return place impl trait
                MethodViolationCode::AsyncFn => true, // async fns are return place impl trait

                MethodViolationCode::StaticMethod => false, // TODO: Static method helper system
                MethodViolationCode::ReferencesSelfInput => false,
                MethodViolationCode::ReferencesSelfOutput => false,
                MethodViolationCode::WhereClauseReferencesSelf => false,
                MethodViolationCode::UndispatchableReceiver => false,
                MethodViolationCode::CVariadic => false,
            },
            DynCompatibilityViolation::AssocConst(_) => false,
            //DynCompatibilityViolation::GAT(_) => false,
            //DynCompatibilityViolation::HasNonCompatibleSuperTrait(_) => false,
        }
    }
}

fn dyn_compatibility_all_violations_alt(
    trait_: hir::Trait,
    db: &dyn HirDatabase,
) -> Option<Vec<DynCompatibilityViolation>> {
    let _scope = tracing::info_span!(
        "dyn_compatibility_all_violations_alt",
        trait = %trait_.debug_display(db),
    )
    .entered();
    let lang_items = LangItems::new(db, trait_.krate(db));
    let mut violations: Vec<DynCompatibilityViolation> = vec![];
    let mut cb = |violation: DynCompatibilityViolation| violations.push(violation);

    if trait_
        .all_supertraits(db)
        .iter()
        .any(|&x| Some(x) == lang_items.Sized())
    {
        cb(DynCompatibilityViolation::SizedSelf);
    }

    if predicates_reference_self(db, trait_) {
        cb(DynCompatibilityViolation::SelfReferential);
    }

    // TODO: check for SelfReferential

    for assoc_item in trait_.items_with_supertraits(db) {
        // remove associated items with Self: Sized, but does not exclude Trait : Sized
        if generics_require_sized_self(assoc_item, db) {
            trace!(
                "ignored item {assoc_item} of {trait} since guarded by Sized",
                assoc_item = assoc_item.name(db).unwrap().as_str(),
                trait = trait_.debug_display(db),
            );
            continue;
        }

        match assoc_item {
            hir::AssocItem::Const(it) => cb(DynCompatibilityViolation::AssocConst(it)),
            hir::AssocItem::Function(it) => {
                let _scope = tracing::info_span!(
                    "dyn_compatibility_all_violations_alt for fn",
                    trait = %trait_.debug_display(db),
                    f = %it.debug_display(db),
                )
                .entered();
                virtual_call_violations_for_method(it, db, &mut |mvc| {
                    cb(DynCompatibilityViolation::Method(it, mvc))
                })
            }
            hir::AssocItem::TypeAlias(_it) => {}
        }
    }

    fn predicates_reference_self(db: &dyn HirDatabase, trait_: hir::Trait) -> bool {
        trait_.predicate_types(db).any(|type_| {
            includes_type_in_type(&type_, db, &|ty| {
                if let Some(param) = ty.as_type_param(db) {
                    // Generic parameter Self
                    *param.name(db).symbol() == sym::Self_
                } else {
                    false
                }
            })
        })
    }

    fn generics_require_sized_self(assoc_item: hir::AssocItem, db: &dyn HirDatabase) -> bool {
        let includes_sized = assoc_item.includes_self_sized_bounds(db);
        if includes_sized {
            trace!(
            "ignored item {assoc_item} of {trait} since guarded by Sized",
                assoc_item = assoc_item.name(db).unwrap().as_str(),
                trait = assoc_item.container(db).debug_display(db),
            );
        }
        includes_sized
    }

    violations.is_empty().not().then_some(violations)
}

fn virtual_call_violations_for_method<'db, F>(
    func: hir::Function,
    db: &'db dyn HirDatabase,
    cb: &mut F,
) where
    F: FnMut(MethodViolationCode),
{
    if !func.has_self_param(db) {
        cb(MethodViolationCode::StaticMethod);
    }

    if func.is_async(db) {
        cb(MethodViolationCode::AsyncFn);
    }

    let is_self_ty = |ty: &hir::Type<'db>| {
        if let Some(param) = ty.as_type_param(db) {
            // Generic parameter Self
            *param.name(db).symbol() == sym::Self_
        } else {
            false
        }
    };

    if func
        .params_without_self(db)
        .iter()
        .any(|x| includes_type_in_type(x.ty(), db, &is_self_ty))
    {
        cb(MethodViolationCode::ReferencesSelfInput);
    }

    if includes_type_in_type(&func.ret_ty(db), db, &is_self_ty) {
        cb(MethodViolationCode::ReferencesSelfOutput);
    }

    let params = hir::GenericDef::from(func).params0(db);

    if includes_type_in_generic_params_cs_constraints(&params, &is_self_ty, db) {
        cb(MethodViolationCode::WhereClauseReferencesSelf);
    }
}

fn includes_type_in_generic_params_cs_constraints<'db>(
    params: &[hir::GenericParam],
    cond: &impl Fn(&hir::Type<'db>) -> bool,
    db: &'db dyn HirDatabase,
) -> bool {
    generic_types(params)
        .filter(|param| param.is_ignored(db).not())
        .flat_map(|param| {
            collect_assoc_type_params(param, param.ty(db), db).map(move |instance| {
                let (param_instance, aliases) = instance.as_assoc_of_type_param(db).unwrap();

                assert_eq!(param_instance, param);

                (param, aliases.clone())
            })
        })
        .flat_map(|(param, aliases)| {
            let param_type = aliases
                .iter()
                .fold(param.ty(db), |ty, &(alias, ref generics)| {
                    let generics = generics.iter().flatten().cloned().collect::<Vec<_>>();
                    ty.normalize_trait_assoc_type(db, &generics, alias)
                        .unwrap_or_else(|| {
                            panic!(
                                "Unable to resolve {}::{} of {} with {:?}",
                                variant_or_none!(alias.container(db), hir::ItemContainer::Trait)
                                    .unwrap()
                                    .debug_display(db),
                                alias.name(db).as_str(),
                                ty.debug_display(db),
                                generics
                                    .iter()
                                    .map(|x| x.debug_display(db))
                                    .collect::<Vec<_>>()
                            )
                        })
                });

            match param.trait_bounds_of_nested_type_with_args(&param_type, db) {
                Either::Right(_) => Vec::new(),
                Either::Left(traits) => traits,
            }
        })
        .flat_map(|(_trait, args)| args)
        .any(|t| cond(&t))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DynCompatibilityViolation {
    SizedSelf,
    SelfReferential,
    Method(hir::Function, MethodViolationCode),
    AssocConst(hir::Const),
    //GAT(hir::TypeAlias),
    // This doesn't exist in rustc, but added for better visualization
    //HasNonCompatibleSuperTrait(hir::Trait),
}
