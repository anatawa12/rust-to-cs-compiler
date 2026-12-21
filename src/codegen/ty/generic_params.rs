use crate::codegen::CodeGenerator;
use crate::codegen::simple_extensions::*;
use crate::codegen::ty::trait_assoc_types::collect_assoc_type_params;
use crate::codegen::ty::{CsTypeOption, generic_types};
use crate::codegen::witness::WitnessGoal;
use hir::db::HirDatabase;
use hir::{HasContainer, Type, TypeAlias};
use ra_internal::type_alias::TypeAliasExt;
use ra_internal::*;

/// Where a C# type parameter of an item comes from.
#[allow(clippy::enum_variant_names)]
#[derive(Clone)]
pub enum CsTypeParamSource<'db> {
    TypeParam(usize),
    TraitStaticTypeParam(usize),
    AliasOfParam(usize, Vec<TraitTypeAlias<'db>>),
    TraitStaticAliasOfParam(usize, Vec<TraitTypeAlias<'db>>),
    /// The witness of a trait bound (see `witness`), with the type arguments of the item applied.
    Witness(WitnessGoal<'db>),
    /// A type given at the use site (see `erased_receiver_type_arg`).
    Type(Type<'db>),
}

#[derive(Clone)]
pub struct TraitTypeAlias<'db> {
    alias: hir::TypeAlias,
    generics: Vec<hir::Type<'db>>,
}

impl<'db> TraitTypeAlias<'db> {
    fn new(alias: TypeAlias, generics: Vec<hir::Type<'db>>) -> Self {
        Self { alias, generics }
    }
}

impl CsTypeParamSource<'_> {
    /// The index of the type parameter, None for a witness.
    pub fn index(&self) -> Option<usize> {
        match *self {
            CsTypeParamSource::TypeParam(idx) => Some(idx),
            CsTypeParamSource::TraitStaticTypeParam(idx) => Some(idx),
            CsTypeParamSource::AliasOfParam(idx, _) => Some(idx),
            CsTypeParamSource::TraitStaticAliasOfParam(idx, _) => Some(idx),
            CsTypeParamSource::Witness(_) | CsTypeParamSource::Type(_) => None,
        }
    }

    pub fn is_static_container(&self) -> bool {
        match *self {
            CsTypeParamSource::TypeParam(_) => false,
            CsTypeParamSource::AliasOfParam(_, _) => false,
            CsTypeParamSource::Witness(_) => false,
            CsTypeParamSource::Type(_) => false,

            CsTypeParamSource::TraitStaticTypeParam(_) => true,
            CsTypeParamSource::TraitStaticAliasOfParam(_, _) => true,
        }
    }
}

impl<'db> CodeGenerator<'db> {
    /// The C# type parameters of `def`, for the type arguments `generics` of the item itself and
    /// `parent_generics` of the impl or trait it is in (the witnesses of the bounds of an inherent
    /// impl are type parameters of its methods). The arguments may be left empty to declare the
    /// item.
    pub fn generic_params_cs_sources(
        &self,
        def: hir::GenericDef,
        parent_generics: &[Type<'db>],
        generics: &[Type<'db>],
    ) -> Vec<CsTypeParamSource<'db>> {
        let db = self.db;

        let mut type_params = Vec::new();

        if let hir::GenericDef::Trait(trait_) = def
            && (self.is_witness_trait(trait_) || self.with_self_in_cs(trait_))
        {
            type_params.insert(0, CsTypeParamSource::TypeParam(0));
            if self.needs_statics_cs(trait_, generics.to_vec()) {
                type_params.insert(1, CsTypeParamSource::TraitStaticTypeParam(0));
            }
        }

        for (index, param) in generic_types(&def.params0(db)).enumerate() {
            if param.is_ignored(db) {
                continue;
            }

            if !self.special_type_param(&param.ty(db)).is_special_impl() {
                type_params.push(CsTypeParamSource::TypeParam(index));
                if (self.legacy_bounds(param.trait_bounds_with_args(db)).iter())
                    .any(|&(t, _)| t.needs_statics(db))
                {
                    type_params.push(CsTypeParamSource::TraitStaticTypeParam(index));
                }
            }

            for instance in collect_assoc_type_params(param, param.ty(db), db) {
                let (param_instance, aliases) = instance.as_assoc_of_type_param(db).unwrap();
                let aliases = aliases
                    .into_iter()
                    .map(|(alias, generics)| {
                        TraitTypeAlias::new(alias, generics.into_iter().flatten().collect())
                    })
                    .collect::<Vec<_>>();

                assert_eq!(param_instance, param);

                if self.special_type_param(&instance).is_special_impl() {
                    continue;
                }

                type_params.push(CsTypeParamSource::AliasOfParam(index, aliases.clone()));

                if self
                    .legacy_bounds(
                        param
                            .trait_bounds_of_nested_type_with_args(&instance, db)
                            .expect_left("generic params assoc types must not be a projection"),
                    )
                    .iter()
                    .any(|&(t, _)| t.needs_statics(db))
                {
                    type_params.push(CsTypeParamSource::TraitStaticAliasOfParam(
                        index,
                        aliases.clone(),
                    ));
                }
            }
        }

        if let hir::GenericDef::Trait(trait_) = def {
            for alias in trait_.assoc_types_for_cs(db) {
                type_params.push(CsTypeParamSource::AliasOfParam(
                    0,
                    vec![TraitTypeAlias::new(alias, generics[1..].to_vec())],
                ));

                if (self.legacy_bounds(alias.bounds(db)).iter()).any(|&(t, _)| t.needs_statics(db)) {
                    type_params.push(CsTypeParamSource::TraitStaticAliasOfParam(
                        0,
                        vec![TraitTypeAlias::new(alias, generics[1..].to_vec())],
                    ));
                }
            }
        }

        type_params.extend(
            (self.witness_goals(def, parent_generics, generics).into_iter())
                .map(CsTypeParamSource::Witness),
        );

        type_params
    }

    /// Whether a type with the trait bound has a `_statics` type parameter in C#.
    pub fn needs_statics_cs(&self, trait_: hir::Trait, args: Vec<Type<'db>>) -> bool {
        let args = if args.is_empty() {
            generic_types(&hir::GenericDef::from(trait_).params0(self.db))
                .map(|x| x.ty(self.db))
                .collect()
        } else {
            args
        };
        (self.legacy_bounds([(trait_, args)]).iter()).any(|&(t, _)| t.needs_statics(self.db))
    }

    /// The trait bounds of `def` passed as witnesses, with the type arguments applied when they
    /// are given.
    ///
    /// ADTs have none (the C# classes have no witness type parameters), nor do traits (the
    /// witnesses are type parameters of the impls and of the `Defaults` class).
    pub fn witness_goals(
        &self,
        def: hir::GenericDef,
        parent_generics: &[Type<'db>],
        generics: &[Type<'db>],
    ) -> Vec<WitnessGoal<'db>> {
        let db = self.db;
        // the goals of the declaration with the arguments to apply. The duplicates are removed by
        // the declaration, since two type parameters may be given the same type.
        let mut groups = vec![];
        match def {
            hir::GenericDef::Function(f) => {
                // the bounds of an inherent impl go to its methods
                if let hir::ItemContainer::Impl(impl_) = f.container(db)
                    && impl_.trait_(db).is_none()
                {
                    groups.push(self.own_bound_goals(impl_.into(), &[], parent_generics));
                }
                groups.push(self.own_bound_goals(def, parent_generics, generics));
            }
            hir::GenericDef::Impl(_) => {
                groups.push(self.own_bound_goals(def, &[], generics));
            }
            _ => {}
        }
        let mut seen = std::collections::HashSet::new();
        let mut result = vec![];
        for (goals, args) in groups {
            for goal in self.elaborate_witness_goals(goals) {
                if seen.insert(self.witness_key(&goal)) {
                    result.push(match &args {
                        Some(args) => goal.instantiate(db, args),
                        None => goal,
                    });
                }
            }
        }
        result
    }

    /// The witnesses that a default method of the trait can use: `Self: Trait` with its
    /// supertraits, and the bounds of the parameters and associated types of the trait.
    pub fn trait_env_goals(&self, trait_: hir::Trait) -> Vec<WitnessGoal<'db>> {
        let db = self.db;
        let def = hir::GenericDef::from(trait_);
        let identity = generic_types(&def.params0(db)).map(|x| x.ty(db)).collect();
        let mut goals = vec![WitnessGoal::new(trait_, identity)];
        goals.extend(self.own_bound_goals(def, &[], &[]).0);
        // the bounds of the associated types of the trait (`type Error: Error;`)
        let self_param = generic_types(&def.params0(db)).next().unwrap();
        for instance in super::trait_assoc_types::collect_own_assoc_types(trait_, db) {
            if let itertools::Either::Left(bounds) =
                self_param.trait_bounds_of_nested_type_with_args(&instance, db)
            {
                goals.extend(bounds.into_iter().map(|(t, args)| WitnessGoal::new(t, args)));
            }
        }
        self.elaborate_witness_goals(goals)
    }

    /// The bounds of the type parameters of `def` and of their associated types, as declared, with
    /// the arguments to instantiate them with (None for the declaration).
    #[allow(clippy::type_complexity)]
    fn own_bound_goals(
        &self,
        def: hir::GenericDef,
        parent_generics: &[Type<'db>],
        generics: &[Type<'db>],
    ) -> (Vec<WitnessGoal<'db>>, Option<Vec<Type<'db>>>) {
        let db = self.db;
        let params = generic_types(&def.params0(db)).collect::<Vec<_>>();
        let parent_count = match def {
            hir::GenericDef::Function(f) => match f.container(db) {
                hir::ItemContainer::Impl(impl_) => {
                    generic_types(&hir::GenericDef::from(impl_).params0(db)).count()
                }
                hir::ItemContainer::Trait(trait_) => {
                    generic_types(&hir::GenericDef::from(trait_).params0(db)).count()
                }
                _ => 0,
            },
            _ => 0,
        };
        // the declaration of the item keeps its own type parameters
        let apply = generics.len() == params.len()
            && parent_generics.len() == parent_count
            && !(generics.is_empty() && parent_generics.is_empty());
        let mut all_generics = (parent_generics.iter().chain(generics))
            .cloned()
            .collect::<Vec<_>>();
        // the type parameter of the derived `Hash::hash` is that of the method of the trait (see
        // `params0`), whose parent is the trait: its parameters are `Self`, then `H`
        if let hir::GenericDef::Function(f) = def
            && f.is_builtin_derive(db)
            && let hir::ItemContainer::Impl(impl_) = f.container(db)
            && apply
        {
            let self_ty = impl_.self_ty(db).instantiate(db, parent_generics);
            all_generics = std::iter::once(self_ty).chain(generics.iter().cloned()).collect();
        }

        let mut goals = vec![];
        // a method of an inherent impl may bound the type parameters of the impl in its where
        // clauses (`fn get<Q>(&self, k: &Q) where K: Borrow<Q>`). Not those of builtin types
        // (`fn to_vec(&self) where T: Clone` of `[T]`), whose methods are hand-written
        // TODO: the witnesses of those
        if let hir::GenericDef::Function(f) = def
            && let hir::ItemContainer::Impl(impl_) = f.container(db)
            && impl_.trait_(db).is_none()
            && impl_.self_ty(db).as_adt().is_some()
        {
            for param in generic_types(&hir::GenericDef::from(impl_).params0(db)) {
                if param.is_ignored(db) {
                    continue;
                }
                // the type in the environment of the method, where its parameters are in scope
                let ty = param.ty(db).with_owner(def);
                let bounds = ra_internal::generic_def::GenericDefExt::own_trait_bounds_of_type_with_args(def, &ty, db);
                for (trait_, args) in bounds {
                    if !crate::codegen::ty::ignored_trait(trait_, db) {
                        goals.push(WitnessGoal::new(trait_, args));
                    }
                }
            }
        }
        for param in params {
            if param.is_ignored(db) {
                continue;
            }
            let derive = matches!(def, hir::GenericDef::Impl(impl_) if impl_.is_builtin_derive());
            // the parameters of a builtin derive impl are those of the type: only the bounds
            // declared on the type, not those `trait_bounds_with_args` gathers from its impls
            let mut bounds = if derive {
                (param.trait_bounds_with_args_self(db).into_iter())
                    .filter(|&(trait_, _)| !crate::codegen::ty::ignored_trait(trait_, db))
                    .collect()
            } else {
                param.trait_bounds_with_args(db)
            };
            for instance in collect_assoc_type_params(param, param.ty(db), db) {
                if let itertools::Either::Left(nested) =
                    param.trait_bounds_of_nested_type_with_args(&instance, db)
                {
                    bounds.extend(nested);
                }
            }
            // a builtin derive impl bounds each type parameter by its trait (`T: Clone` of
            // `impl<T: Clone> Clone for Option<T>`), the other parameters of the trait being
            // `Self` (`T: PartialEq<T>`)
            if let hir::GenericDef::Impl(impl_) = def
                && impl_.is_builtin_derive()
                && let Some(trait_) = impl_.trait_(db)
            {
                let count = generic_types(&hir::GenericDef::from(trait_).params0(db)).count();
                bounds.push((trait_, vec![param.ty(db); count]));
            }
            for (trait_, args) in bounds {
                goals.push(WitnessGoal::new(trait_, args));
            }
        }
        (goals, apply.then_some(all_generics))
    }

    /// Renders the type parameters at a use site, with the witnesses that prove the bounds.
    pub fn map_cs_type_param_source(
        &self,
        params: &[CsTypeParamSource<'db>],
        instances: &[hir::Type<'db>],
    ) -> impl Iterator<Item = String> {
        (params.iter()).map(|x| match x {
            CsTypeParamSource::Witness(goal) => self.witness_cs(goal),
            _ => self.rust_type_to_cs_options(
                &resolve_cs_type_param_source(x, instances, self.db),
                CsTypeOption::static_container(x.is_static_container()),
            ),
        })
    }
}

pub fn resolve_cs_type_param_source<'db>(
    source: &CsTypeParamSource<'db>,
    generic_types: &[hir::Type<'db>],
    db: &'db dyn HirDatabase,
) -> hir::Type<'db> {
    match *source {
        CsTypeParamSource::TypeParam(i) | CsTypeParamSource::TraitStaticTypeParam(i) => {
            generic_types[i].clone()
        }
        CsTypeParamSource::AliasOfParam(i, ref aliases)
        | CsTypeParamSource::TraitStaticAliasOfParam(i, ref aliases) => {
            let mut ty = generic_types[i].clone();
            for &TraitTypeAlias {
                alias,
                ref generics,
            } in aliases
            {
                ty = ty
                    .normalize_assoc(db, generics, alias)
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
                    });
            }
            ty
        }
        CsTypeParamSource::Type(ref ty) => ty.clone(),
        CsTypeParamSource::Witness(_) => panic!("a witness has no type"),
    }
}
