use crate::codegen::CodeGenerator;
use crate::codegen::body::eir;
use crate::codegen::output::Code;
use crate::codegen::simple_extensions::*;
use crate::codegen::ty::generic_params::CsTypeParamSource;
use hir::db::HirDatabase;
use hir::{HasContainer, HasCrate, sym};
use crate::codegen::witness::WitnessGoal;
use ra_internal::{LangItems, TraitSelection, TypeExt as _, select_trait_impl};

type TraitRef<'db> = (hir::Trait, Vec<hir::Type<'db>>);

#[allow(unused)]
pub enum ResolvedFunction<'db> {
    Static {
        self_ty: hir::Type<'db>,
        trait_: Option<TraitRef<'db>>,
        function_name: String,
        generic_sources: Vec<CsTypeParamSource<'db>>,
        generic_args: Vec<hir::Type<'db>>,
        args_map: Option<Vec<ArgSource>>,
    },
    Method {
        trait_: Option<TraitRef<'db>>,
        function_name: String,
        generic_sources: Vec<CsTypeParamSource<'db>>,
        generic_args: Vec<hir::Type<'db>>,
        /// Whether to write the type arguments. C# can infer only those that appear in the
        /// parameters, but the generic parameters of hand-written methods may differ from ours.
        explicit_generics: bool,
        args_map: Option<(ArgSource, Vec<ArgSource>)>,
    },
    ModuleFunction {
        function_path: String,
        generic_sources: Vec<CsTypeParamSource<'db>>,
        generic_args: Vec<hir::Type<'db>>,
        args_map: Option<Vec<ArgSource>>,
    },
    /// A function of a witness trait, called on its witness: `default(W).m_F<..>(self, ..)`.
    Witness {
        witness: String,
        function_name: String,
        generic_sources: Vec<CsTypeParamSource<'db>>,
        generic_args: Vec<hir::Type<'db>>,
    },
    /// A call of a delegate of a bound of a delegate trait, or of the static method of its impl
    /// with the delegates of its bounds after the arguments (see `delegate`).
    Delegate { callee: String, delegates: Vec<String> },
    OmitCall {
        comment: String,
    },
}

pub enum ArgSource {
    Source(usize),
    CustomExpr(Code),
}

impl<'db> CodeGenerator<'db> {
    /// Resolves the function call to the actual function type
    ///
    /// This may return a different function than the original function call.
    pub fn resolve_function(
        &self,
        f: hir::Function,
        args: Vec<hir::Type<'db>>,
    ) -> ResolvedFunction<'db> {
        let (parent_args, f_args) = self.extract_generic_args(f, args);
        let db = self.db;
        let lang_items = LangItems::new(db, f.krate(db));

        // T::into<U> => U::from(T), with the witness of `U: From<T>` when an impl proves it: the
        // blanket `impl<T, U: From<T>> Into<U> for T` only forwards to it. In generic code with a
        // `T: Into<U>` bound, the witness of the bound is called (the generic way below).
        if *f.name(db).symbol() == sym::into
            && let Some(into_trait) = lang_items.Into()
            && let Some(trait_params) =
                resolve_trait_impl(f, into_trait, parent_args.as_deref(), db)
        {
            let [self_ty, target_ty] = trait_params.as_slice() else {
                panic!("Into trait type params (self)");
            };

            if target_ty == self_ty
                || self.rust_type_to_cs(target_ty) == self.rust_type_to_cs(self_ty)
            {
                return ResolvedFunction::OmitCall {
                    comment: "/*omit Into::into method*/".into(),
                };
            }
            if let Some(from_trait) = lang_items.From()
                && let TraitSelection::Impl { impl_, args } = select_trait_impl(
                    db,
                    from_trait,
                    &[target_ty.resolve_associated_type(db), self_ty.resolve_associated_type(db)],
                )
            {
                return ResolvedFunction::Witness {
                    witness: format!("default({})", self.impl_witness_cs(impl_, &args)),
                    function_name: "m_From/*convert from Into::into method*/".into(),
                    generic_sources: Vec::new(),
                    generic_args: Vec::new(),
                };
            }
        }

        // str::parse<U> => replace with U::from_str()
        if *f.name(db).symbol() == sym::parse
            && let hir::ItemContainer::Impl(impl_) = f.container(self.db)
            && let ref self_ty = impl_.self_ty(self.db)
            && let Some(type_) = self_ty.as_builtin()
            && type_.is_str()
        {
            let [target_ty] = f_args.as_slice() else {
                panic!("Into trait type params (self)");
            };

            if target_ty == self_ty
                || self.rust_type_to_cs(target_ty) == self.rust_type_to_cs(self_ty)
            {
                return ResolvedFunction::OmitCall {
                    comment: "/*omit str::parse method*/".into(),
                };
            }
            // the witness of `F: FromStr`
            let goal = (self.witness_goals(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args))
                .into_iter()
                .find(|goal| Some(goal.trait_) == lang_items.FromStr())
                .expect("the FromStr bound of parse");
            return ResolvedFunction::Witness {
                witness: self.witness_receiver_cs(&goal, "m_FromStr"),
                function_name: "m_FromStr/*convert from str::parse method*/".into(),
                generic_sources: Vec::new(),
                generic_args: Vec::new(),
            };
        }

        // T::collect<B>() => B::from_iter
        if f.name(db).as_str() == "collect"
            && let Some(iterator_trait) = lang_items.Iterator()
            && let Some(_trait_params) =
                resolve_trait_impl(f, iterator_trait, parent_args.as_deref(), db)
        {
            // the witness of `B: FromIterator<Self::Item>`
            let goal = (self.witness_goals(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args))
                .into_iter()
                .find(|goal| self.core_iter_trait_name(goal.trait_) == Some("FromIterator"))
                .expect("the FromIterator bound of collect");
            return ResolvedFunction::Witness {
                witness: self.witness_receiver_cs(&goal, "m_FromIter"),
                function_name: "m_FromIter/*collect*/".into(),
                generic_sources: Vec::new(),
                generic_args: Vec::new(),
            };
        }

        if f.name(self.db).as_str() == "encode_utf8"
            && let hir::ItemContainer::Impl(impl_) = f.container(self.db)
            && let self_ty = impl_.self_ty(self.db)
            && let Some(type_) = self_ty.as_builtin()
            && type_.is_char()
        {
            return ResolvedFunction::Method {
                trait_: None,
                function_name: "ToString".into(),
                generic_sources: vec![],
                generic_args: vec![],
                explicit_generics: false,
                args_map: Some((ArgSource::Source(0), vec![])),
            };
        }

        if f.name(self.db).as_str() == "new"
            && let hir::ItemContainer::Impl(impl_) = f.container(self.db)
            && let self_ty = impl_.self_ty(self.db)
            && let Some(adt) = self_ty.as_adt()
            && let hir::Adt::Struct(struct_) = adt
            && Some(struct_) == lang_items.OwnedBox()
        {
            return ResolvedFunction::OmitCall {
                comment: "/*omit Box::new method*/".into(),
            };
        }

        if f.name(self.db).as_str() == "as_ref"
            && let hir::ItemContainer::Impl(impl_) = f.container(self.db)
            && let self_ty = impl_.self_ty(self.db)
            && let Some(adt) = self_ty.as_adt()
            && let hir::Adt::Struct(struct_) = adt
            && Some(struct_) == lang_items.OwnedBox()
        {
            return ResolvedFunction::OmitCall {
                comment: "/*omit Box::as_ref method*/".into(),
            };
        }

        // a function of a delegate trait: the delegate of the bound, or the method of the impl
        match f.container(db) {
            hir::ItemContainer::Trait(trait_) if self.is_delegate_trait(trait_) => {
                let goal = WitnessGoal::new(trait_, parent_args.clone().unwrap());
                let (callee, delegates) = self.delegate_callee(self.witness_cs(&goal));
                return ResolvedFunction::Delegate { callee, delegates };
            }
            // an impl for an `r2cs_fixed` ADT is that of the type (see below)
            hir::ItemContainer::Impl(impl_)
                if let Some(trait_) = impl_.trait_(db)
                    && self.is_delegate_trait(trait_)
                    && let Some(fixed) = impl_.self_ty(db).as_adt().and_then(|adt| self.fixed_type_of_adt(adt)) =>
            {
                let goal = WitnessGoal::new(trait_, vec![fixed]);
                let (callee, delegates) = self.delegate_callee(self.witness_cs(&goal));
                return ResolvedFunction::Delegate { callee, delegates };
            }
            hir::ItemContainer::Impl(impl_) if impl_.trait_(db).is_some_and(|t| self.is_delegate_trait(t)) => {
                let args = parent_args.clone().unwrap_or_default();
                let (function_path, sources) = self.delegate_impl_path(impl_, &args);
                return ResolvedFunction::Delegate { callee: function_path, delegates: self.delegate_args(&sources) };
            }
            _ => {}
        }

        // a function of a witness trait, or of an impl of one
        let witness_call = match f.container(db) {
            hir::ItemContainer::Trait(trait_) if self.is_witness_trait(trait_) => {
                let goal = WitnessGoal::new(trait_, parent_args.clone().unwrap());
                Some(self.witness_receiver_cs(&goal, &self.function_name(f)))
            }
            // an impl for an ADT that is another type (`r2cs_fixed`), which is not emitted: the
            // impl of the trait for that type (`Value::deserialize(d)` of serde-value with
            // `--serde-json`). Only for the impls without type parameters, of the traits whose
            // only type parameter is `Self`.
            hir::ItemContainer::Impl(impl_)
                if let Some(trait_) = impl_.trait_(db)
                    && self.is_witness_trait(trait_)
                    && let Some(fixed) = impl_.self_ty(db).as_adt().and_then(|adt| self.fixed_type_of_adt(adt)) =>
            {
                assert!(
                    parent_args.as_deref().is_none_or(|a| a.is_empty())
                        && trait_.type_or_const_param_count(db, false) == 0,
                    "a call into an impl with type parameters for an `r2cs_fixed` ADT"
                );
                let goal = WitnessGoal::new(trait_, vec![fixed]);
                Some(self.witness_receiver_cs(&goal, &self.function_name(f)))
            }
            hir::ItemContainer::Impl(impl_)
                if impl_.trait_(db).is_some_and(|t| self.is_witness_trait(t)) =>
            {
                // the impls of a type that compares itself have no witness structs
                let ty = impl_.self_ty(db);
                if let Some(trait_) = impl_.trait_(db)
                    && matches!(self.core_cmp_trait_name(trait_), Some("Ord" | "PartialOrd"))
                    && ty.as_adt().is_some_and(|adt| self.is_comparable_adt(adt))
                {
                    let args = if Some(trait_) == self.lang_items.Ord() { vec![ty] } else { vec![ty.clone(), ty] };
                    Some(self.witness_receiver_cs(&WitnessGoal::new(trait_, args), &self.function_name(f)))
                } else {
                    Some(format!("default({})", self.impl_witness_cs(impl_, parent_args.as_deref().unwrap())))
                }
            }
            _ => None,
        };
        if let Some(witness) = witness_call {
            return ResolvedFunction::Witness {
                witness,
                function_name: self.function_name(f),
                generic_sources: self.generic_params_cs_sources(
                    f.into(),
                    parent_args.as_deref().unwrap_or(&[]),
                    &f_args,
                ),
                generic_args: f_args,
            };
        }

        // generic way
        match f.container(db) {
            hir::ItemContainer::Impl(_) if let Some(adt) = self.string_adt_of_method(f) => {
                ResolvedFunction::ModuleFunction {
                    function_path: format!("{}.{}", self.cs_type_adt_class(adt), self.function_name(f)),
                    generic_sources: self.generic_params_cs_sources(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args),
                    generic_args: f_args,
                    args_map: None,
                }
            }
            hir::ItemContainer::Impl(impl_) => {
                let self_ty = (impl_.self_ty(db)).instantiate(db, parent_args.as_ref().unwrap());

                if f.self_param(db).is_some() {
                    let mut generic_sources = self.generic_params_cs_sources(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args);
                    // with `--cs-lists`, the methods of slices with witnesses are classic
                    // extension methods (of the interface), which take the element type first
                    if self.cs_lists
                        && generic_sources.iter().any(|x| matches!(x, CsTypeParamSource::Witness(_)))
                        && let Some(element) = self_ty.as_slice()
                    {
                        generic_sources.insert(0, CsTypeParamSource::Type(element));
                    }
                    // with `int_sizes`, `usize` is `int`, as `i32` is: the methods that differ
                    // for the unsigned type have their own names (`Core/IntArith.cs`)
                    let mut function_name = self.function_name(f);
                    if self.int_sizes
                        && self_ty.as_builtin().is_some_and(|b| b.name().as_str() == "usize")
                        && differs_for_unsigned(f.name(db).as_str())
                    {
                        function_name.push_str("Usize");
                    }
                    ResolvedFunction::Method {
                        trait_: None,
                        function_name,
                        generic_sources,
                        generic_args: f_args,
                        explicit_generics: self.is_transpiled_here(f) || self.has_witness(f),
                        args_map: None,
                    }
                } else {
                    ResolvedFunction::Static {
                        self_ty,
                        trait_: None,
                        function_name: self.function_name(f),
                        generic_sources: self.generic_params_cs_sources(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args),
                        generic_args: f_args,
                        args_map: None,
                    }
                }
            }
            hir::ItemContainer::Trait(trait_) => {
                if f.self_param(db).is_some() {
                    let mut generic_sources = self.generic_params_cs_sources(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args);
                    // the hand-written methods with witnesses are classic extension methods that
                    // take the receiver's erased type arguments first
                    if generic_sources.iter().any(|x| matches!(x, CsTypeParamSource::Witness(_)))
                        && let Some(self_ty) = parent_args.as_ref().and_then(|x| x.first())
                        && let Some(tys) = self.erased_receiver_type_args(trait_, self_ty)
                    {
                        generic_sources.splice(0..0, tys.into_iter().map(CsTypeParamSource::Type));
                    }
                    ResolvedFunction::Method {
                        trait_: Some((trait_, parent_args.clone().unwrap())),
                        function_name: self.function_name(f),
                        generic_sources,
                        generic_args: f_args,
                        explicit_generics: self.is_transpiled_here(f) || self.has_witness(f),
                        args_map: None,
                    }
                } else {
                    ResolvedFunction::Static {
                        self_ty: parent_args.as_ref().unwrap()[0].clone(),
                        trait_: Some((trait_, parent_args.clone().unwrap())),
                        function_name: self.function_name(f),
                        generic_sources: self.generic_params_cs_sources(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args),
                        generic_args: f_args,
                        args_map: None,
                    }
                }
            }
            hir::ItemContainer::Module(module) => {
                let mut path = self.module_class_cs(module);
                path.push('.');
                path.push_str(&self.function_name(f));
                ResolvedFunction::ModuleFunction {
                    function_path: path,
                    generic_sources: self.generic_params_cs_sources(f.into(), parent_args.as_deref().unwrap_or(&[]), &f_args),
                    generic_args: f_args,
                    args_map: None,
                }
            }
            unsupported => {
                panic!("Unsupported function container type: {:?}", unsupported);
            }
        }
    }

    pub fn resolve_builtin_function(
        &self,
        builtin: &eir::BuiltinItem,
    ) -> Option<ResolvedFunction<'db>> {
        match builtin {
            eir::BuiltinItem::DisplayStr => Some(ResolvedFunction::Method {
                trait_: None,
                function_name: "ToString".into(),
                generic_sources: vec![],
                generic_args: vec![],
                explicit_generics: false,
                args_map: Some((ArgSource::Source(0), vec![])),
            }),
            eir::BuiltinItem::DebugStr => Some(ResolvedFunction::Method {
                trait_: None,
                function_name: "DebugStr".into(),
                generic_sources: vec![],
                generic_args: vec![],
                explicit_generics: false,
                args_map: Some((ArgSource::Source(0), vec![])),
            }),
        }
    }
}

impl CodeGenerator<'_> {
    /// Whether `f` has witness type parameters, which C# cannot infer.
    fn has_witness(&self, f: hir::Function) -> bool {
        !self.witness_goals(f.into(), &[], &[]).is_empty()
    }

    /// Whether `f` is transpiled in this run, so its C# generic parameters are the ones we compute.
    fn is_transpiled_here(&self, f: hir::Function) -> bool {
        f.krate(self.db) == self.krate && !crate::codegen::item_exclusion::is_r2cs_native(f, self.db)
    }
}

fn resolve_trait_impl<'db>(
    f: hir::Function,
    trait_: hir::Trait,
    parent_args: Option<&[hir::Type<'db>]>,
    db: &'db dyn HirDatabase,
) -> Option<Vec<hir::Type<'db>>> {
    if f.container(db) == hir::ItemContainer::Trait(trait_) {
        Some(parent_args.unwrap().to_vec())
    } else if let hir::ItemContainer::Impl(impl_) = f.container(db)
        && let Some(trait_ref) = impl_.trait_ref(db)
        && trait_ref.trait_() == trait_
    {
        let parent_args = parent_args.unwrap();
        Some(
            (hir::GenericDef::Trait(trait_).params0(db).into_iter())
                .enumerate()
                .filter(|(_, x)| matches!(x, hir::GenericParam::TypeParam(_)))
                .flat_map(|(i, _)| trait_ref.get_type_argument(i))
                .map(move |x| x.instantiate(db, parent_args))
                .collect(),
        )
    } else {
        None
    }
}

/// The inherent methods of the integers whose results differ between `usize` and the `int` it is
/// in C# with `int_sizes`, for the values of `usize`.
fn differs_for_unsigned(name: &str) -> bool {
    ["saturating_", "checked_", "overflowing_", "wrapping_"].iter().any(|prefix| name.starts_with(prefix))
        || matches!(name, "leading_zeros" | "is_power_of_two" | "next_power_of_two")
}
