use crate::codegen::item_exclusion;
use crate::codegen::CodeGenerator;
use crate::codegen::simple_extensions::*;
use crate::codegen::ty::trait_assoc_types::{self, non_self_args, super_traits_with_args};
use crate::codegen::ty::generic_types;
use crate::codegen::witness::WitnessGoal;
use hir::db::HirDatabase;
use hir::{HasContainer, Type, TypeAlias};
use ra_internal::*;

/// Where a C# type parameter of an item comes from.
#[allow(clippy::enum_variant_names)]
#[derive(Clone)]
pub enum CsTypeParamSource<'db> {
    TypeParam(usize),
    AliasOfParam(usize, Vec<TraitTypeAlias<'db>>),
    /// The witness of a trait bound (see `witness`), with the type arguments of the item applied.
    Witness(WitnessGoal<'db>),
    /// A type given at the use site (see `erased_receiver_type_args`).
    Type(Type<'db>),
}

#[derive(Clone)]
pub struct TraitTypeAlias<'db> {
    alias: hir::TypeAlias,
    generics: Vec<hir::Type<'db>>,
}

impl TraitTypeAlias<'_> {
    pub fn alias(&self) -> hir::TypeAlias {
        self.alias
    }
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
            CsTypeParamSource::AliasOfParam(idx, _) => Some(idx),
            CsTypeParamSource::Witness(_) | CsTypeParamSource::Type(_) => None,
        }
    }
}

impl<'db> CodeGenerator<'db> {
    /// The associated types of the bounds of the type parameter on `ty` (see
    /// `trait_assoc_types::collect_assoc_type_params`), with those of the supertraits of the
    /// witness traits (`T::Output` of `T: IndexMut<I>`, whose witness interface takes it).
    pub fn assoc_type_params_of(&self, param: hir::TypeParam, ty: Type<'db>) -> Vec<Type<'db>> {
        self.assoc_type_params_of_bounds(param, param.trait_bounds_with_args(self.db), ty)
    }

    /// `assoc_type_params_of` for the given bounds of the type parameter.
    pub fn assoc_type_params_of_bounds(
        &self,
        param: hir::TypeParam,
        bounds: Vec<(hir::Trait, Vec<Type<'db>>)>,
        ty: Type<'db>,
    ) -> Vec<Type<'db>> {
        let db = self.db;
        let mut traits = vec![];
        for (trait_, args) in bounds {
            if self.is_witness_trait(trait_) {
                let supers = super_traits_with_args(trait_, &ty, &non_self_args(trait_, &args, db), db);
                traits.push((trait_, args));
                traits.extend(supers.into_iter().filter(|&(t, _)| self.is_witness_trait(t)));
            } else {
                traits.push((trait_, args));
            }
        }
        trait_assoc_types::collect_assoc_type_params_of_bounds(param, traits, ty, db).collect()
    }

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
        }

        for (index, param) in generic_types(&def.params0(db)).enumerate() {
            // a fixed type parameter (see `fixed`) is its type
            if param.is_ignored(db) || self.is_fixed_param(param) {
                continue;
            }

            if !self.special_type_param(&param.ty(db)).is_special_impl() {
                type_params.push(CsTypeParamSource::TypeParam(index));
            }

            for instance in self.assoc_type_params_of(param, param.ty(db)) {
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

                type_params.push(CsTypeParamSource::AliasOfParam(index, aliases));
            }
        }

        if let hir::GenericDef::Trait(trait_) = def {
            for alias in trait_.assoc_types_for_cs(db) {
                type_params.push(CsTypeParamSource::AliasOfParam(
                    0,
                    vec![TraitTypeAlias::new(alias, generics[1..].to_vec())],
                ));
            }
            // the methods of a witness trait may name the associated types of its supertraits
            // (`Self::Output` of `IndexMut<Idx>: Index<Idx>`), which follow its own
            if self.is_witness_trait(trait_) {
                for (super_trait, args) in super_traits_with_args(trait_, &generics[0], &generics[1..], db) {
                    for alias in super_trait.assoc_types_for_cs(db) {
                        type_params.push(CsTypeParamSource::AliasOfParam(
                            0,
                            vec![TraitTypeAlias::new(alias, args.clone())],
                        ));
                    }
                }
            }
        }

        // the type parameters of an impl whose methods are extension methods with them (see
        // `impl_params_go_to_methods`): `E` of `impl<I: Iterator, E> Seq<I, E>` or of
        // `impl<T, E> Option<Result<T, E>>` is not a type parameter of the class there
        if let hir::GenericDef::Function(f) = def
            && let hir::ItemContainer::Impl(impl_) = f.container(db)
            && f.has_self_param(db)
            && self.impl_params_go_to_methods(impl_)
        {
            let impl_params = generic_types(&hir::GenericDef::from(impl_).params0(db)).collect::<Vec<_>>();
            for (index, param) in impl_params.iter().enumerate() {
                if param.is_ignored(db)
                    || self.is_fixed_param(*param)
                    || self.special_type_param(&param.ty(db)).is_special_impl()
                {
                    continue;
                }
                let ty = if parent_generics.len() == impl_params.len() {
                    parent_generics[index].clone()
                } else {
                    param.ty(db)
                };
                type_params.push(CsTypeParamSource::Type(ty));
            }
        }

        // the associated types of the bounds of an inherent impl (`impl<T: Deref> Option<T>`)
        // go to its methods with the witnesses (the C# class has the type parameters of the type
        // only): the projection (`P_T_Target`) to declare them, the type at the use site
        if let hir::GenericDef::Function(f) = def
            && let hir::ItemContainer::Impl(impl_) = f.container(db)
            && impl_.trait_(db).is_none()
            && impl_.self_ty(db).as_adt().is_some()
        {
            let impl_params = generic_types(&hir::GenericDef::from(impl_).params0(db)).collect::<Vec<_>>();
            for (index, param) in impl_params.iter().enumerate() {
                if param.is_ignored(db) || self.is_fixed_param(*param) {
                    continue;
                }
                // the bounds of the impl, then those of the where clauses of the method
                // (`fn as_deref(&self) where T: Deref`), in its environment
                let method_ty = param.ty(db).with_owner(def);
                let method_bounds = ra_internal::generic_def::GenericDefExt::own_trait_bounds_of_type_with_args(def, &method_ty, db);
                let mut seen = std::collections::HashSet::new();
                // those the C# class has (`A_T_NonZeroInner` of `NonZero<T: ZeroablePrimitive>`)
                let alias_chain = |ty: &Type<'db>| {
                    ty.as_assoc_of_type_param(db)
                        .map(|(_, aliases)| aliases.into_iter().map(|(alias, _)| alias).collect::<Vec<_>>())
                };
                let adt_ty = impl_.self_ty(db);
                let (adt, adt_args) = adt_ty.as_adt_with_args().unwrap();
                let adt_params = generic_types(&hir::GenericDef::from(adt).params0(db)).collect::<Vec<_>>();
                let class_chains = (adt_args.iter().flatten().zip(&adt_params))
                    .filter(|(arg, _)| arg.as_type_param(db) == Some(*param))
                    .flat_map(|(_, adt_param)| self.assoc_type_params_of(*adt_param, adt_param.ty(db)))
                    .filter_map(|x| alias_chain(&x))
                    .collect::<Vec<_>>();
                let instances = (self.assoc_type_params_of(*param, param.ty(db)).into_iter())
                    .chain(self.assoc_type_params_of_bounds(*param, method_bounds, method_ty))
                    .filter(|x| alias_chain(x).is_none_or(|chain| !class_chains.contains(&chain)))
                    .filter(|x| seen.insert(x.debug_display(db).to_string()))
                    .collect::<Vec<_>>();
                for instance in instances {
                    if self.special_type_param(&instance).is_special_impl() {
                        continue;
                    }
                    if parent_generics.len() == impl_params.len() {
                        let (_, aliases) = instance.as_assoc_of_type_param(db).unwrap();
                        let aliases = (aliases.into_iter())
                            .map(|(alias, generics)| {
                                TraitTypeAlias::new(alias, generics.into_iter().flatten().collect())
                            })
                            .collect::<Vec<_>>();
                        let source = CsTypeParamSource::AliasOfParam(index, aliases);
                        type_params.push(CsTypeParamSource::Type(resolve_cs_type_param_source(
                            &source,
                            parent_generics,
                            db,
                        )));
                    } else {
                        type_params.push(CsTypeParamSource::Type(instance));
                    }
                }
            }
        }

        type_params.extend(
            (self.witness_goals(def, parent_generics, generics).into_iter())
                .map(CsTypeParamSource::Witness),
        );

        type_params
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
        let default_keys = self.default_key_collection(def);
        let mut seen = std::collections::HashSet::new();
        let mut result = vec![];
        for (goals, args) in groups {
            for goal in self.elaborate_witness_goals(goals) {
                // the keys are compared by the equality of C# (`r2cs_default_key_equality`)
                if default_keys && self.is_key_equality_trait(goal.trait_) {
                    continue;
                }
                // the goals on fixed type parameters are of their types (see `fixed`)
                if goal.args.iter().any(|arg| self.map_fixed(arg).is_some()) {
                    continue;
                }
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

    /// Whether `def` is a method of an inherent impl of a map or set that compares and hashes its
    /// keys by the equality of C# (`r2cs_default_key_equality`).
    fn default_key_collection(&self, def: hir::GenericDef) -> bool {
        let db = self.db;
        if let hir::GenericDef::Function(f) = def
            && let hir::ItemContainer::Impl(impl_) = f.container(db)
            && impl_.trait_(db).is_none()
            && let Some(adt) = impl_.self_ty(db).as_adt()
        {
            item_exclusion::has_attr(adt, "r2cs_default_key_equality", db)
        } else {
            false
        }
    }

    fn is_key_equality_trait(&self, trait_: hir::Trait) -> bool {
        matches!(
            trait_.name(self.db).as_str(),
            "Eq" | "PartialEq" | "Hash" | "Borrow" | "Equivalent"
        )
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
        // clauses (`fn get<Q>(&self, k: &Q) where K: Borrow<Q>`). Of builtin types, whose methods
        // are hand-written, only those of `builtin_methods_with_witnesses`
        // TODO: the witnesses of the others (`fn to_vec(&self) where T: Clone` of `[T]`)
        if let hir::GenericDef::Function(f) = def
            && let hir::ItemContainer::Impl(impl_) = f.container(db)
            && impl_.trait_(db).is_none()
            && (impl_.self_ty(db).as_adt().is_some() || builtin_method_with_witnesses(f, &impl_.self_ty(db), db))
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
        // the bounds on other types that name type parameters (`String: Borrow<Q>` of
        // `fn get<Q>(&self, key: &Q) where String: Borrow<Q>`)
        if matches!(def, hir::GenericDef::Function(_) | hir::GenericDef::Impl(_)) {
            let bounds = ra_internal::generic_def::GenericDefExt::own_trait_bounds_of_other_types(def, db);
            for (trait_, args) in bounds {
                if !crate::codegen::ty::ignored_trait(trait_, db) {
                    goals.push(WitnessGoal::new(trait_, args));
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
            for instance in self.assoc_type_params_of(param, param.ty(db)) {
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
        (params.iter())
            .filter(|x| !matches!(x, CsTypeParamSource::Witness(g) if self.is_delegate_trait(g.trait_)))
            .map(|x| match x {
            CsTypeParamSource::Witness(goal) => self.witness_cs(goal),
            _ => self.rust_type_to_cs(&resolve_cs_type_param_source(x, instances, self.db)),
        })
    }
}

pub fn resolve_cs_type_param_source<'db>(
    source: &CsTypeParamSource<'db>,
    generic_types: &[hir::Type<'db>],
    db: &'db dyn HirDatabase,
) -> hir::Type<'db> {
    match *source {
        CsTypeParamSource::TypeParam(i) => {
            generic_types[i].clone()
        }
        CsTypeParamSource::AliasOfParam(i, ref aliases) => {
            let mut ty = generic_types[i].clone();
            for &TraitTypeAlias {
                alias,
                ref generics,
            } in aliases
            {
                // the arguments of the trait (`E` of `T: IntoDeserializer<'de, E>`) are in the
                // generics of the declaration: instantiate them as the type parameter is. Those of
                // the bounds of a method of the impl have the owner of the method, which has more
                // type parameters; the parameters of the impl in them are the same as those of
                // the type parameter
                let generics = (generics.iter())
                    .map(|generic| {
                        if generic.owner_unifies_with(&ty) {
                            generic.clone()
                        } else if generic.owner_type_param_count(db) == generic_types.len() {
                            generic.instantiate(db, generic_types)
                        } else {
                            generic.with_owner_of(&ty)
                        }
                    })
                    .collect::<Vec<_>>();
                ty = ty
                    .normalize_assoc(db, &generics, alias)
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

/// The hand-written methods of builtin types that take the witnesses of the bounds of their where
/// clauses: those of `[T]` that compare the elements (`T: PartialEq`), which would otherwise
/// compare them by C# `Equals`.
fn builtin_method_with_witnesses(f: hir::Function, self_ty: &hir::Type<'_>, db: &dyn hir::db::HirDatabase) -> bool {
    self_ty.as_slice().is_some()
        && matches!(f.name(db).as_str(), "contains" | "starts_with" | "ends_with" | "strip_prefix" | "strip_suffix")
}
