use crate::internal::TyFromType;
use hir::{HasCrate, Type};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::Ty;
use std::cell::RefCell;
use std::collections::HashMap;

type Inner<'db> = HashMap<Ty<'db>, Ty<'db>>;

pub struct TyMap<'db> {
    inner: RefCell<Inner<'db>>,
}

impl<'db> Default for TyMap<'db> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'db> TyMap<'db> {
    pub fn new() -> Self {
        Self {
            inner: RefCell::new(Inner::new()),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.inner.borrow().is_empty()
    }

    pub(super) fn get(&self, ty: Ty<'db>) -> Ty<'db> {
        self.inner.borrow().get(&ty).copied().unwrap_or(ty)
    }

    pub fn map_type_recursively(
        &self,
        ty: &Type<'db>,
        db: &'db dyn HirDatabase,
    ) -> Option<Type<'db>> {
        if self.is_empty() {
            None
        } else {
            let (ty, krate, owner) = (ty.ns_ty(), ty.krate(db), ty.owner_id());
            let ty = ty.map_bound(|ty| {
                hir_ty::next_solver::fold::fold_tys(
                    hir_ty::next_solver::DbInterner::new_with(db, krate.into()),
                    ty,
                    |ty| self.get(ty),
                )
            });
            Some(Type::from_ty_owner(ty, owner))
        }
    }

    pub fn modify(&self) -> NewTypeMapScope<'db, '_> {
        NewTypeMapScope::new(self)
    }
}

pub struct NewTypeMapScope<'db, 'a> {
    type_map: &'a TyMap<'db>,
    original_map: Inner<'db>,
}

impl<'db, 'a> NewTypeMapScope<'db, 'a> {
    pub fn new(code_gen: &'a TyMap<'db>) -> Self {
        Self {
            type_map: code_gen,
            original_map: code_gen.inner.borrow().clone(),
        }
    }

    pub fn insert(&mut self, old: Type<'db>, new: Type<'db>) {
        self.type_map
            .inner
            .borrow_mut()
            .insert(old.ns_ty().skip_binder(), new.ns_ty().skip_binder());
    }
}
impl<'db, 'a> Drop for NewTypeMapScope<'db, 'a> {
    fn drop(&mut self) {
        *self.type_map.inner.borrow_mut() = std::mem::take(&mut self.original_map);
    }
}

/// The type with its type parameters replaced by `f` where it gives a type (with no parameters of
/// its own: `Type::instantiate_with_errors`), or None if none is replaced.
pub fn map_type_params<'db>(
    ty: &Type<'db>,
    db: &'db dyn HirDatabase,
    f: impl Fn(hir::TypeParam) -> Option<Type<'db>>,
) -> Option<Type<'db>> {
    map_type_params_and_adts(ty, db, f, |_| None)
}

/// `map_type_params`, also with the ADTs without type arguments replaced by `f_adt` where it gives
/// a type.
pub fn map_type_params_and_adts<'db>(
    ty: &Type<'db>,
    db: &'db dyn HirDatabase,
    f: impl Fn(hir::TypeParam) -> Option<Type<'db>>,
    f_adt: impl Fn(hir::Adt) -> Option<Type<'db>>,
) -> Option<Type<'db>> {
    use rustc_type_ir::inherent::IntoKind;
    let changed = std::cell::Cell::new(false);
    let (ns_ty, krate, owner) = (ty.ns_ty(), ty.krate(db), ty.owner_id());
    let mapped = ns_ty.map_bound(|ty| {
        hir_ty::next_solver::fold::fold_tys(hir_ty::next_solver::DbInterner::new_with(db, krate.into()), ty, |ty| {
            match ty.kind() {
                rustc_type_ir::TyKind::Param(param) => match f(hir::TypeParam::from(param.id)) {
                    Some(new) => {
                        changed.set(true);
                        new.ns_ty().skip_binder()
                    }
                    None => ty,
                },
                rustc_type_ir::TyKind::Adt(def, args) if args.types().next().is_none() => {
                    match f_adt(hir::Adt::from(def.def_id())) {
                        Some(new) => {
                            changed.set(true);
                            new.ns_ty().skip_binder()
                        }
                        None => ty,
                    }
                }
                _ => ty,
            }
        })
    });
    changed.get().then(|| Type::from_ty_owner(mapped, owner))
}

/// The type with its projections on types without parameters (`<Fixed as MapAccess<'de>>::Error`)
/// normalized in `krate`, whose impls they are of: the crate of the type may not see the impls of
/// the fixed types (serde_core does not depend on the crate of its `r2cs_fixed` types).
pub fn normalize_projections_in_crate<'db>(ty: &Type<'db>, db: &'db dyn HirDatabase, krate: hir::Crate) -> Type<'db> {
    use hir_ty::next_solver::infer::DbInternerInferExt;
    use hir_ty::next_solver::infer::traits::ObligationCause;
    use hir_ty::next_solver::{DbInterner, Region};
    use rustc_type_ir::inherent::IntoKind;
    use rustc_type_ir::{TypeVisitableExt, TypingMode};
    let interner = DbInterner::new_with(db, krate.into());
    let (ns_ty, owner) = (ty.ns_ty(), ty.owner_id());
    let mapped = ns_ty.map_bound(|ty| {
        hir_ty::next_solver::fold::fold_tys(interner, ty, |ty| {
            let rustc_type_ir::TyKind::Alias(alias) = ty.kind() else {
                return ty;
            };
            // (those with parameters are left to the crate of the type, whose impls they may be of)
            if !matches!(alias.kind, rustc_type_ir::AliasTyKind::Projection { .. }) || ty.has_non_region_param() {
                return ty;
            }
            let infcx = interner.infer_ctxt().build(TypingMode::non_body_analysis());
            let with_vars = rustc_type_ir::fold_regions(interner, ty, |_, _| infcx.next_region_var(hir_ty::Span::Dummy));
            let normalized = infcx
                .at(&ObligationCause::dummy(), hir_ty::next_solver::ParamEnv::empty())
                .deeply_normalize(with_vars)
                .unwrap_or(with_vars);
            let normalized = infcx.resolve_vars_if_possible(normalized);
            // not normalized, or only in part (the impl is of a crate that `krate` does not see)
            if matches!(normalized.kind(), rustc_type_ir::TyKind::Alias(_)) || normalized.has_infer_types() {
                return ty;
            }
            rustc_type_ir::fold_regions(interner, normalized, |region, _| {
                if matches!(region.kind(), rustc_type_ir::RegionKind::ReVar(_)) { Region::error(interner) } else { region }
            })
        })
    });
    Type::from_ty_owner(mapped, owner)
}
