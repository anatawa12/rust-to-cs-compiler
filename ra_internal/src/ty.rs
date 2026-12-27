mod resolve_assoc;
mod type_to_string;

use super::internal::{TyExt, TyFromType};
use crate::TypeOwnerId;
use crate::ty::type_to_string::TypeToString;
use hir::HasContainer;
use hir_def::{GenericParamId, HasModule, TypeAliasId};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{
    AliasTy, Clause, ClauseKind, DbInterner, EarlyBinder, ErrorGuaranteed, GenericArg, GenericArgs,
    Region, TraitAssocTyId, TraitRef, Ty, TyKind, Unnormalized,
};
use rustc_type_ir::inherent::{BoundExistentialPredicates as _, GenericArg as _, IntoKind, Term as _};
use rustc_type_ir::{AliasTyKind, Interner, Upcast};
use std::hash::Hash;

type BoundsProvider<'db> =
    fn(&hir::Type<'db>, &'db dyn HirDatabase) -> Vec<(hir::Trait, Vec<hir::Type<'db>>)>;

pub trait TypeExt<'db> {
    fn error(db: &'db dyn HirDatabase, krate: hir::Crate) -> Self;
    fn is_error(&self) -> bool;

    fn with_owner(&self, owner: impl Into<hir::GenericDef>) -> Self;
    /// The type with the owner of `other`, whose type parameters it refers to.
    fn with_owner_of(&self, other: &Self) -> Self;
    /// Whether the type parameters of `self` and `other` are of the same generic definition (or
    /// either has none), so that they can be put in one type.
    fn owner_unifies_with(&self, other: &Self) -> bool;
    /// The number of the type parameters of the generic definition of the type parameters of
    /// `self`, with those of its parents (0 if it has none).
    fn owner_type_param_count(&self, db: &'db dyn HirDatabase) -> usize;

    /// `hir::Type::normalize_trait_assoc_type`, keeping the owner of `self`: hir gives the result
    /// the owner of the alias, so the type parameters of `self` in it are read as the parameters of
    /// the trait.
    fn normalize_assoc(
        &self,
        db: &'db dyn HirDatabase,
        args: &[hir::Type<'db>],
        alias: hir::TypeAlias,
    ) -> Option<hir::Type<'db>>;

    fn as_impl_traits_with_params(
        &self,
        db: &'db dyn HirDatabase,
    ) -> Option<Vec<(hir::Trait, Vec<Option<hir::Type<'db>>>)>>;

    /// The function whose return type declares this `impl Trait` (the opaque type), if it is one
    fn impl_trait_function(&self, db: &'db dyn HirDatabase) -> Option<hir::Function>;

    /// This tries to resolve `<impl SomeTrait<Assoc = SomeType> as SomeTrait>::Assoc` to a simpler type
    fn resolve_associated_type(&self, db: &'db dyn HirDatabase) -> hir::Type<'db>;

    /// Normalizes the associated types in the type by the bounds of its environment
    /// (`<V as Visitor>::Value` with `V: Visitor<Value = Content>` is `Content`), before the type is
    /// instantiated into another environment that does not have them. The type itself if it cannot
    /// be normalized.
    fn normalize_in_own_env(&self, db: &'db dyn HirDatabase) -> hir::Type<'db>;

    /// Returns Some if the type is `<SomeT as SomeTrait>::AssociatedType`
    fn as_associated_type(
        &self,
    ) -> Option<(hir::Type<'db>, Vec<Option<hir::Type<'db>>>, hir::TypeAlias)>;

    /// Returns `self::{$alias[N]}` associated type
    fn new_associated_type(
        &self,
        aliases: &[hir::TypeAlias],
        db: &'db dyn HirDatabase,
        bounds_provider: BoundsProvider<'db>,
    ) -> hir::Type<'db>;

    /// Returns if this type is a array type. This doesn't require the length to be known unlike [`Type::as_array`]
    fn as_array_unsized(&self, db: &'db dyn HirDatabase) -> Option<hir::Type<'db>>;

    /// The principal trait of `dyn Trait<A, ..>` and its arguments without `Self`.
    fn as_dyn_trait_with_args(&self) -> Option<(hir::Trait, Vec<hir::Type<'db>>)>;

    /// The types the projections of a `dyn` type are bound to (`R` of `dyn FnMut() -> R`, the
    /// `Output = R` of its `FnOnce`)
    fn dyn_projection_types(&self) -> Vec<hir::Type<'db>>;

    // you should add members above this line. below this line is the debug utility
    /// Debug display the type with much information as possible
    fn ty_string(&self, db: &'db dyn HirDatabase) -> impl std::fmt::Debug;
}

impl<'db> TypeExt<'db> for hir::Type<'db> {
    fn error(db: &'db dyn HirDatabase, krate: hir::Crate) -> Self {
        Self::from_ty_owner(
            EarlyBinder::bind(Ty::new(
                DbInterner::new_no_crate(db),
                TyKind::Error(ErrorGuaranteed),
            )),
            krate,
        )
    }

    fn is_error(&self) -> bool {
        matches!(self.ns_ty().skip_binder().kind(), TyKind::Error(_))
    }

    // Can be try_rebase_into_owner, but it does not handle builtinderive
    fn with_owner(&self, owner: impl Into<hir::GenericDef>) -> Self {
        Self::from_ty_owner(self.ns_ty(), owner.into())
    }

    fn with_owner_of(&self, other: &Self) -> Self {
        Self::from_ty_owner(self.ns_ty(), other.owner_id())
    }

    fn owner_type_param_count(&self, db: &'db dyn HirDatabase) -> usize {
        let TypeOwnerId::GenericDefId(def) = self.owner_id() else {
            return 0;
        };
        let interner = DbInterner::new_no_crate(db);
        let mut count = 0;
        GenericArgs::for_item(interner, def.into(), |_, id, _, _| {
            if let GenericParamId::TypeParamId(_) = id {
                count += 1;
            }
            GenericArg::error_from_id(interner, id)
        });
        count
    }

    fn owner_unifies_with(&self, other: &Self) -> bool {
        use crate::internal::TypeOwnerId;
        match (self.owner_id(), other.owner_id()) {
            (TypeOwnerId::NoParams(_), _) | (_, TypeOwnerId::NoParams(_)) => true,
            (TypeOwnerId::GenericDefId(a), TypeOwnerId::GenericDefId(b)) => a == b,
            (TypeOwnerId::BuiltinDeriveImplId(a), TypeOwnerId::BuiltinDeriveImplId(b)) => a == b,
            _ => false,
        }
    }

    fn normalize_assoc(
        &self,
        db: &'db dyn HirDatabase,
        args: &[hir::Type<'db>],
        alias: hir::TypeAlias,
    ) -> Option<hir::Type<'db>> {
        // the bound regions of an enclosing binder (`&'f [u8]` of `for<'f> FnOnce(&'f [u8])`)
        // cannot be normalized with; the regions do not matter to the C# type
        let interner = DbInterner::new_no_crate(db);
        let args = (args.iter())
            .map(|arg| {
                let ty = arg.ns_ty().map_bound(|ty| {
                    rustc_type_ir::fold_regions(interner, ty, |region, depth| {
                        match region.kind() {
                            rustc_type_ir::RegionKind::ReBound(rustc_type_ir::BoundVarIndexKind::Bound(index), _)
                                if index >= depth =>
                            {
                                Region::new_erased(interner)
                            }
                            _ => region,
                        }
                    })
                });
                hir::Type::from_ty_owner(ty, arg.owner_id())
            })
            .collect::<Vec<_>>();
        #[allow(clippy::disallowed_methods)]
        let normalized = self.normalize_trait_assoc_type(db, &args, alias)?;
        Some(normalized.with_owner_of(self))
    }

    fn as_impl_traits_with_params(
        &self,
        db: &'db dyn HirDatabase,
    ) -> Option<Vec<(hir::Trait, Vec<Option<hir::Type<'db>>>)>> {
        impl_trait_bounds(self.ns_ty().skip_binder(), db).map(|it| {
            it.into_iter()
                .filter_map(|pred| match pred.kind().skip_binder() {
                    ClauseKind::Trait(trait_ref) => {
                        let trait_ref = trait_ref.trait_ref;

                        let types = trait_ref
                            .args
                            .as_slice()
                            .iter()
                            ./*flat_*/map(|arg| Some(self.derived(arg.as_type()?)))
                            .collect::<Vec<_>>();
                        Some((hir::Trait::from(trait_ref.def_id.0), types))
                    }
                    _ => None,
                })
                .collect()
        })
    }

    fn impl_trait_function(&self, db: &'db dyn HirDatabase) -> Option<hir::Function> {
        let TyKind::Alias(AliasTy { kind: AliasTyKind::Opaque { def_id }, .. }) =
            self.ns_ty().skip_binder().kind()
        else {
            return None;
        };
        match def_id.0.loc(db) {
            hir_ty::ImplTraitId::ReturnTypeImplTrait(function, _) => Some(function.into()),
            hir_ty::ImplTraitId::TypeAliasImplTrait(..) => None,
        }
    }

    fn resolve_associated_type(&self, db: &'db dyn HirDatabase) -> hir::Type<'db> {
        resolve_assoc::resolve_associated_type(self, db)
    }

    fn normalize_in_own_env(&self, db: &'db dyn HirDatabase) -> hir::Type<'db> {
        resolve_assoc::normalize_in_own_env(self, db)
    }

    fn as_associated_type(
        &self,
    ) -> Option<(hir::Type<'db>, Vec<Option<hir::Type<'db>>>, hir::TypeAlias)> {
        self.ns_ty()
            .skip_binder()
            .as_associated_type()
            .map(|(ty, args, alias_id)| {
                (
                    self.derived(ty),
                    args.into_iter()
                        .map(|x| x.ty().map(|ty| self.derived(ty)))
                        .collect::<Vec<_>>(),
                    hir::TypeAlias::from(alias_id),
                )
            })
    }

    fn new_associated_type(
        &self,
        aliases: &[hir::TypeAlias],
        db: &'db dyn HirDatabase,
        bounds_provider: BoundsProvider<'db>,
    ) -> hir::Type<'db> {
        let interner = DbInterner::new_with(db, self.env(db).krate);
        let self_ty = self.ns_ty().skip_binder();
        let env = self.env(db);
        let mut clauses = env.param_env.clauses().to_vec();
        let mut ty = self_ty;
        for &alias in aliases {
            let alias_id = TypeAliasId::from(alias);
            let hir::ItemContainer::Trait(container) = alias.container(db) else {
                unreachable!();
            };
            if let traits = bounds_provider(&self.derived(ty), db)
                .into_iter()
                .filter(|&(trait_, _)| trait_ == container)
                .collect::<Vec<_>>()
                && !traits.is_empty()
            {
                assert!(traits.len() == 1);
                let (_trait, trait_args) = { traits }.swap_remove(0);
                let mut parsed_iter = trait_args.iter().map(|x| x.ns_ty());
                let generic_args =
                    GenericArgs::for_item(interner, alias_id.into(), |_, y, _, _| {
                        if let GenericParamId::TypeParamId(_) = y {
                            if let Some(ty) = parsed_iter.next() {
                                ty.skip_binder().into()
                            } else {
                                GenericArg::error_from_id(interner, y)
                            }
                        } else {
                            GenericArg::error_from_id(interner, y)
                        }
                    });
                ty = Ty::new(
                    interner,
                    TyKind::Alias(AliasTy::new_from_args(
                        interner,
                        AliasTyKind::Projection {
                            def_id: TraitAssocTyId(alias_id),
                        },
                        generic_args,
                    )),
                );
                // We need to find bounds from impl
                clauses.extend(
                    interner
                        .item_self_bounds(alias_id.into())
                        .iter_instantiated(interner, generic_args)
                        .map(Unnormalized::skip_norm_wip),
                );
            } else {
                ty = Ty::new(
                    interner,
                    TyKind::Alias(
                        AliasTy::new_from_args(
                            interner,
                            AliasTyKind::Projection {
                                def_id: TraitAssocTyId(alias_id),
                            },
                            GenericArgs::error_for_item(interner, alias_id.into()),
                        )
                        .with_replaced_self_ty(interner, ty),
                    ),
                )
            }
        }
        self.derived(ty)
    }

    fn as_array_unsized(&self, _db: &'db dyn HirDatabase) -> Option<hir::Type<'db>> {
        if let TyKind::Array(inner, _size) = self.ns_ty().skip_binder().kind() {
            Some(self.derived(inner))
        } else {
            None
        }
    }

    fn as_dyn_trait_with_args(&self) -> Option<(hir::Trait, Vec<hir::Type<'db>>)> {
        let TyKind::Dynamic(bounds, _) = self.ns_ty().skip_binder().kind() else {
            return None;
        };
        let principal = bounds.principal()?.skip_binder();
        let args = (principal.args.iter())
            .filter_map(|arg| arg.as_type())
            .map(|ty| self.derived(ty))
            .collect();
        Some((hir::Trait::from(principal.def_id.0), args))
    }

    fn dyn_projection_types(&self) -> Vec<hir::Type<'db>> {
        let TyKind::Dynamic(bounds, _) = self.ns_ty().skip_binder().kind() else {
            return Vec::new();
        };
        (bounds.projection_bounds().into_iter())
            .filter_map(|projection| projection.skip_binder().term.as_type())
            .map(|ty| self.derived(ty))
            .collect()
    }

    fn ty_string(&self, db: &'db dyn HirDatabase) -> impl std::fmt::Debug {
        std::fmt::from_fn(move |f| {
            std::fmt::Debug::fmt(
                &TypeToString {
                    db,
                    interner: DbInterner::new_with(db, self.env(db).krate),
                }
                .ty_to_str(self.ns_ty().skip_binder()),
                f,
            )
        })
    }
}

fn impl_trait_bounds<'db>(ty: Ty<'db>, db: &'db dyn HirDatabase) -> Option<Vec<Clause<'db>>> {
    if let TyKind::Coroutine(coroutine_id, _args) = ty.kind() {
        // impl_trait_bounds returns TraitRef without self type specified
        let interner = DbInterner::new_no_crate(db);

        let owner = coroutine_id.0.loc(db).owner;
        let krate = owner.krate(db);
        if let Some(future_trait) = hir_def::lang_item::lang_items(db, krate).Future {
            // This is only used by type walking.
            // Parameters will be walked outside, and projection predicate is not used.
            // So just provide the Future trait.
            let impl_bound = TraitRef::new_from_args(
                interner,
                future_trait.into(),
                GenericArgs::new_from_slice(&[GenericArg::from(ty)]),
            )
            .upcast(interner);
            Some(vec![impl_bound])
        } else {
            None
        }
    } else {
        ty.impl_trait_bounds(db)
    }
}

#[repr(transparent)]
pub struct TyEq<'db>(hir::Type<'db>);

impl PartialEq for TyEq<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0.ns_ty() == other.0.ns_ty()
    }
}

impl Eq for TyEq<'_> {}

impl Hash for TyEq<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.ns_ty().hash(state);
    }
}

mod ty_eq {
    use crate::TyEq;
    use std::slice;

    pub trait WrapWithTyEq {
        type Wrapped;
        fn wrap(self) -> Self::Wrapped;
    }

    macro_rules! impl_wrap {
        ($(for<$($l: lifetime),+>)? |$self: ident: $self_ty: ty| -> $wrapped_ty: ty $out: block) => {
            impl$(<$($l),+>)? WrapWithTyEq for $self_ty {
                type Wrapped = $wrapped_ty;
                fn wrap($self: $self_ty) -> Self::Wrapped {
                    $out
                }
            }
        };
    }

    impl_wrap!(for<'db> |self: hir::Type<'db>| -> TyEq<'db> {
        #[expect(clippy::init_numbered_fields)] // I don't know why but TyEq(self) is not accepted
        TyEq { 0: self }
    });
    impl_wrap!(for<'db> |self: *const hir::Type<'db>| -> *const TyEq<'db> {
        self as *const TyEq<'db>
    });
    impl_wrap!(for<'db> |self: *mut hir::Type<'db>| -> *mut TyEq<'db> { self as *mut TyEq<'db> });
    impl_wrap!(for<'db> |self: Vec<hir::Type<'db>>| -> Vec<TyEq<'db>> {
        let (ptr, len, cap) = self.into_raw_parts();
        unsafe { Vec::from_raw_parts(TyEq::wrap(ptr), len, cap) }
    });
    impl_wrap!(
        for<'db, 'a> |self: &'a Vec<hir::Type<'db>>| -> &'a [TyEq<'db>] {
            TyEq::wrap(self.as_slice())
        }
    );
    impl_wrap!(
        for<'db, 'a> |self: &'a [hir::Type<'db>]| -> &'a [TyEq<'db>] {
            let (ptr, len) = (self.as_ptr(), self.len());
            unsafe { slice::from_raw_parts(TyEq::wrap(ptr), len) }
        }
    );
    impl_wrap!(
        for<'db, 'a> |self: &'a mut [hir::Type<'db>]| -> &'a mut [TyEq<'db>] {
            let (ptr, len) = (self.as_mut_ptr(), self.len());
            unsafe { slice::from_raw_parts_mut(TyEq::wrap(ptr), len) }
        }
    );
}

impl<'db> TyEq<'db> {
    pub fn wrap<P: ty_eq::WrapWithTyEq>(ty: P) -> P::Wrapped {
        ty.wrap()
    }
}

pub fn generic_args_types<'db>(
    args: GenericArgs<'db>,
    owner: impl Into<TypeOwnerId>,
) -> Vec<hir::Type<'db>> {
    use crate::internal::TyFromType;
    let owner = owner.into();
    args.iter()
        .filter_map(|x| Some(hir::Type::from_ty_owner(EarlyBinder::bind(x.ty()?), owner)))
        .collect()
}
